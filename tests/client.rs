use std::collections::HashMap;

use mcapitr::{
    BannerOptions, BulkTarget, Client, Edition, Error, ModeOptions, ServerState, StatusOptions,
    TextField,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn spawn_mock_server<F>(handler: F) -> String
where
    F: Fn(&str, &str) -> (u16, Vec<(&'static str, &'static str)>, String) + Send + Sync + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let mut buf = vec![0u8; 8192];
            let n = socket.read(&mut buf).await.unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let mut parts = req.lines().next().unwrap_or("").split_whitespace();
            let method = parts.next().unwrap_or("GET");
            let target = parts.next().unwrap_or("/");
            let (status, headers, body) = handler(method, target);
            let reason = match status {
                200 => "OK",
                404 => "Not Found",
                429 => "Too Many Requests",
                _ => "Error",
            };
            let mut raw = format!(
                "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
                body.len()
            );
            for (k, v) in headers {
                raw.push_str(&format!("{k}: {v}\r\n"));
            }
            raw.push_str("\r\n");
            raw.push_str(&body);
            let _ = socket.write_all(raw.as_bytes()).await;
        }
    });
    format!("http://{addr}/api/v1")
}

#[tokio::test]
async fn server_status_online_with_mc264_and_query_port() {
    let base = spawn_mock_server(|method, target| {
        assert_eq!(method, "GET");
        assert!(target.contains("edition=java"));
        assert!(target.contains("query=true"));
        assert!(target.contains("queryPort=25575"));
        (
            200,
            vec![("Content-Type", "application/json")],
            r#"{
                "online": true,
                "stale": false,
                "ip_country": "US",
                "roundTripLatency": 11,
                "transport": "https",
                "contact": "https://example.com/discord",
                "query": {"host": "play.example.net", "port": 25565, "connection_id": true},
                "players": {"online": 42, "max": 200},
                "plugins": ["WorldEdit"]
            }"#
            .to_string(),
        )
    })
    .await;

    let client = Client::builder().base_url(base).build().expect("client");
    let status = client
        .server_status(
            "team42@play.example.net",
            &StatusOptions {
                edition: Some(Edition::Java),
                query_port: Some(25575),
                ..Default::default()
            },
        )
        .await
        .expect("status");

    assert!(status.online);
    assert_eq!(status.players.as_ref().map(|p| p.online), Some(42));
    assert_eq!(
        status.contact.as_deref(),
        Some("https://example.com/discord")
    );
    assert_eq!(status.transport.as_deref(), Some("https"));
    assert!(status.query.as_ref().is_some_and(|q| q.connection_id));
}

#[tokio::test]
async fn server_status_decodes_404_offline_payload() {
    let base = spawn_mock_server(|_, _| {
        (
            404,
            vec![("Content-Type", "application/json")],
            r#"{"online":false,"stale":false,"reason_code":"DNS_NO_RECORD","error":"DNS_LOOKUP_FAILED"}"#
                .to_string(),
        )
    })
    .await;

    let client = Client::builder().base_url(base).build().expect("client");
    let status = client
        .server_status("offline.example", &StatusOptions::default())
        .await
        .expect("offline status should decode");
    assert!(!status.online);
    assert_eq!(status.reason_code.as_deref(), Some("DNS_NO_RECORD"));
}

#[tokio::test]
async fn rate_limit_429_returns_api_error_with_retry_after() {
    let base = spawn_mock_server(|_, _| {
        (
            429,
            vec![("Content-Type", "application/json"), ("Retry-After", "45")],
            r#"{"error":"Too many requests"}"#.to_string(),
        )
    })
    .await;

    let client = Client::builder().base_url(base).build().expect("client");
    let err = client
        .server_status("mc.hypixel.net", &StatusOptions::default())
        .await
        .expect_err("expected 429 error");
    match err {
        Error::Api {
            status,
            message,
            retry_after,
            ..
        } => {
            assert_eq!(status, 429);
            assert_eq!(message, "Too many requests");
            assert_eq!(retry_after.as_deref(), Some("45"));
        }
        other => panic!("unexpected error variant: {other:?}"),
    }
}

#[tokio::test]
async fn simple_status_and_text_field_behaviour() {
    let base = spawn_mock_server(|_, target| {
        if target.contains("/simple/stale.example") {
            return (200, vec![("X-MCAPI-State", "stale")], "online".to_string());
        }
        if target.contains("/simple/off.example") {
            return (
                404,
                vec![("X-MCAPI-State", "offline")],
                "offline".to_string(),
            );
        }
        if target.contains("/text/mc.hypixel.net/players") {
            return (200, vec![], "24000".to_string());
        }
        if target.contains("/text/mc.hypixel.net/ping") {
            return (404, vec![], "unavailable".to_string());
        }
        (404, vec![], "offline".to_string())
    })
    .await;

    let client = Client::builder().base_url(base).build().expect("client");
    assert_eq!(
        client
            .simple_status("stale.example", &ModeOptions::default())
            .await
            .expect("stale"),
        ServerState::Stale
    );
    assert_eq!(
        client
            .simple_status("off.example", &ModeOptions::default())
            .await
            .expect("offline"),
        ServerState::Offline
    );
    assert_eq!(
        client
            .text_field(
                "mc.hypixel.net",
                TextField::Players,
                &ModeOptions::default()
            )
            .await
            .expect("players"),
        Some("24000".to_string())
    );
    assert_eq!(
        client
            .text_field("mc.hypixel.net", TextField::Ping, &ModeOptions::default())
            .await
            .expect("unavailable"),
        None
    );
    let err = client
        .text_field("down.example", TextField::Players, &ModeOptions::default())
        .await
        .expect_err("offline text field should error");
    assert!(matches!(err, Error::Api { status: 404, .. }));
}

#[tokio::test]
async fn bulk_status_validates_and_posts() {
    let base = spawn_mock_server(|method, target| {
        assert_eq!(method, "POST");
        assert_eq!(target, "/api/v1/status/bulk");
        (
            200,
            vec![("Content-Type", "application/json")],
            r#"{"count":1,"results":[{"address":"mc.hypixel.net","status_code":200,"data":{"online":true}}]}"#
                .to_string(),
        )
    })
    .await;

    let client = Client::builder().base_url(base).build().expect("client");
    assert!(client.bulk_status(&[]).await.is_err());

    let res = client
        .bulk_status(&[
            BulkTarget::java("mc.hypixel.net"),
            BulkTarget::bedrock("play.example.net:19132"),
        ])
        .await
        .expect("bulk");
    assert_eq!(res.results.len(), 1);
    assert!(res.results[0].data.as_ref().is_some_and(|d| d.online));
}

#[test]
fn url_builders_produce_valid_urls() {
    let client = Client::new().expect("client");
    let banner = client
        .banner_url(
            "mc.hypixel.net",
            &BannerOptions {
                style: Some("modern".to_string()),
                transparent: true,
                lang: Some("tr".to_string()),
                ..Default::default()
            },
        )
        .expect("banner url");
    assert!(banner
        .as_str()
        .starts_with("https://mcapi.tr/api/v1/banner/mc.hypixel.net?"));
    assert!(banner.as_str().contains("transparent=true"));

    let widget = client
        .widget_url("mc.hypixel.net", "medium", "dark", &HashMap::new())
        .expect("widget url");
    assert_eq!(
        widget.as_str(),
        "https://mcapi.tr/api/v1/widget/normal/mc.hypixel.net?theme=dark"
    );
}
