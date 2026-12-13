use std::collections::HashMap;
use std::time::Duration;

use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, USER_AGENT};
use serde::Deserialize;
use serde_json::{json, Value};
use url::Url;

use crate::error::Error;
use crate::models::{
    BannerOptions, BulkStatusResponse, BulkTarget, DiagnosticsResponse, Edition, HealthResponse,
    HistoryOptions, HistoryResponse, IconOptions, ModeOptions, MotdBannerOptions, ServerState,
    ServerStatus, ServersOptions, ServersResponse, StatsResponse, StatusOptions, TextField,
    TrendsOptions, TrendsResponse,
};
use crate::Result;

/// Default public MCAPI.TR API base URL.
pub const DEFAULT_BASE_URL: &str = "https://mcapi.tr/api/v1";

/// Default HTTP request timeout.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(15);

/// Maximum number of servers accepted per `POST /status/bulk` request.
pub const MAX_BULK_TARGETS: usize = 50;

const DEFAULT_USER_AGENT: &str = concat!("mcapitr-rs/", env!("CARGO_PKG_VERSION"));

/// Builder for [`Client`].
#[derive(Debug, Clone)]
pub struct ClientBuilder {
    base_url: String,
    timeout: Duration,
    user_agent: String,
    http_client: Option<reqwest::Client>,
}

impl Default for ClientBuilder {
    fn default() -> Self {
        Self {
            base_url: DEFAULT_BASE_URL.to_string(),
            timeout: DEFAULT_TIMEOUT,
            user_agent: DEFAULT_USER_AGENT.to_string(),
            http_client: None,
        }
    }
}

impl ClientBuilder {
    /// Overrides the base API URL (for testing or custom gateways).
    pub fn base_url(mut self, url: impl Into<String>) -> Self {
        self.base_url = url.into();
        self
    }

    /// Sets the HTTP request timeout.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Sets a custom `User-Agent` header.
    pub fn user_agent(mut self, ua: impl Into<String>) -> Self {
        self.user_agent = ua.into();
        self
    }

    /// Supplies a pre-configured [`reqwest::Client`].
    pub fn http_client(mut self, client: reqwest::Client) -> Self {
        self.http_client = Some(client);
        self
    }

    /// Builds the [`Client`].
    pub fn build(self) -> Result<Client> {
        let trimmed = self.base_url.trim().trim_end_matches('/').to_string();
        let parsed = Url::parse(&trimmed)?;
        if parsed.scheme() != "http" && parsed.scheme() != "https" {
            return Err(Error::InvalidInput(
                "base_url must use http or https".to_string(),
            ));
        }

        let http = match self.http_client {
            Some(client) => client,
            None => {
                let mut headers = HeaderMap::new();
                if let Ok(val) = HeaderValue::from_str(&self.user_agent) {
                    headers.insert(USER_AGENT, val);
                }
                reqwest::Client::builder()
                    .timeout(self.timeout)
                    .default_headers(headers)
                    .build()?
            }
        };

        Ok(Client {
            base_url: parsed,
            http,
            user_agent: self.user_agent,
        })
    }
}

/// Asynchronous client for the public MCAPI.TR HTTP API.
#[derive(Debug, Clone)]
pub struct Client {
    base_url: Url,
    http: reqwest::Client,
    user_agent: String,
}

impl Client {
    /// Creates a client with default settings (`https://mcapi.tr/api/v1`, 15 s timeout).
    pub fn new() -> Result<Self> {
        ClientBuilder::default().build()
    }

    /// Returns a [`ClientBuilder`] for customizing the base URL, timeout, or user agent.
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    fn clean_address(address: &str) -> Result<&str> {
        let trimmed = address.trim();
        if trimmed.is_empty() {
            return Err(Error::InvalidInput(
                "address must be a non-empty string".to_string(),
            ));
        }
        Ok(trimmed)
    }

    fn endpoint_url(&self, segments: &[&str], query: &[(&str, String)]) -> Result<Url> {
        let mut url = self.base_url.clone();
        {
            let mut path = url
                .path_segments_mut()
                .map_err(|()| Error::InvalidInput("base_url cannot be a base".to_string()))?;
            path.pop_if_empty();
            for segment in segments {
                path.push(segment);
            }
        }
        if !query.is_empty() {
            let mut pairs = url.query_pairs_mut();
            for (key, value) in query {
                pairs.append_pair(key, value);
            }
        }
        Ok(url)
    }

    fn apply_mode_query(
        query: &mut Vec<(&'static str, String)>,
        edition: Option<Edition>,
        legacy: Option<bool>,
        bedrock: Option<bool>,
    ) -> Result<()> {
        if let Some(ed) = edition {
            if legacy == Some(true) || bedrock == Some(true) {
                return Err(Error::InvalidInput(
                    "use edition or legacy/bedrock flags, not both".to_string(),
                ));
            }
            query.push(("edition", ed.as_str().to_string()));
            return Ok(());
        }
        if legacy == Some(true) && bedrock == Some(true) {
            return Err(Error::InvalidInput(
                "legacy and bedrock cannot both be true".to_string(),
            ));
        }
        if let Some(val) = legacy {
            query.push(("legacy", val.to_string()));
        }
        if let Some(val) = bedrock {
            query.push(("bedrock", val.to_string()));
        }
        Ok(())
    }

    fn api_error(status: u16, headers: &HeaderMap, body: &[u8], url: &Url) -> Error {
        #[derive(Deserialize)]
        struct ErrBody {
            error: Option<String>,
            message: Option<String>,
            reason_code: Option<String>,
        }

        let retry_after = headers
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .map(ToString::to_string);

        let (message, reason_code) = match serde_json::from_slice::<ErrBody>(body) {
            Ok(parsed) => {
                let msg = parsed
                    .error
                    .or(parsed.message)
                    .unwrap_or_else(|| format!("request failed with HTTP {status}"));
                (msg, parsed.reason_code)
            }
            Err(_) => {
                let text = String::from_utf8_lossy(body).trim().to_string();
                let msg = if !text.is_empty() && text.len() <= 200 && !text.contains('<') {
                    text
                } else {
                    format!("request failed with HTTP {status}")
                };
                (msg, None)
            }
        };

        Error::Api {
            status,
            message,
            reason_code,
            retry_after,
            url: url.to_string(),
        }
    }

    /// Calls `GET /status` to check API health.
    pub async fn health(&self) -> Result<HealthResponse> {
        let url = self.endpoint_url(&["status"], &[])?;
        self.get_json(&url).await
    }

    /// Calls `GET /status/{address}`.
    ///
    /// MCAPI.TR responds with HTTP `404` and a valid JSON body containing `"online": false`
    /// when a server is offline. This method decodes that response and returns `Ok(ServerStatus)`
    /// with `online == false` rather than an error. HTTP 400, 429, and 5xx responses return
    /// [`Error::Api`].
    pub async fn server_status(
        &self,
        address: &str,
        options: &StatusOptions,
    ) -> Result<ServerStatus> {
        let addr = Self::clean_address(address)?;
        let mut query = Vec::new();
        Self::apply_mode_query(
            &mut query,
            options.edition,
            options.legacy,
            options.bedrock,
        )?;
        if let Some(port) = options.query_port {
            if port == 0 {
                return Err(Error::InvalidInput(
                    "query_port must be between 1 and 65535".to_string(),
                ));
            }
            query.push(("query", "true".to_string()));
            query.push(("queryPort", port.to_string()));
        } else if options.query {
            query.push(("query", "true".to_string()));
        }
        if !options.fields.is_empty() {
            query.push(("fields", options.fields.join(",")));
        }

        let url = self.endpoint_url(&["status", addr], &query)?;
        let resp = self
            .http
            .get(url.clone())
            .header(ACCEPT, "application/json")
            .header(USER_AGENT, &self.user_agent)
            .send()
            .await?;
        let status = resp.status().as_u16();
        let headers = resp.headers().clone();
        let body = resp.bytes().await?;

        if !(200..300).contains(&status) && status != 404 {
            return Err(Self::api_error(status, &headers, &body, &url));
        }
        if status == 404 {
            #[derive(Deserialize)]
            struct Probe {
                online: Option<bool>,
            }
            let has_online = serde_json::from_slice::<Probe>(&body)
                .ok()
                .and_then(|p| p.online)
                .is_some();
            if !has_online {
                return Err(Self::api_error(status, &headers, &body, &url));
            }
        }
        Ok(serde_json::from_slice(&body)?)
    }

    /// Calls `GET /simple/{address}` and returns [`ServerState::Online`],
    /// [`ServerState::Stale`], or [`ServerState::Offline`].
    pub async fn simple_status(
        &self,
        address: &str,
        options: &ModeOptions,
    ) -> Result<ServerState> {
        let addr = Self::clean_address(address)?;
        let mut query = Vec::new();
        Self::apply_mode_query(
            &mut query,
            options.edition,
            options.legacy,
            options.bedrock,
        )?;
        let url = self.endpoint_url(&["simple", addr], &query)?;
        let resp = self
            .http
            .get(url.clone())
            .header(ACCEPT, "text/plain")
            .header(USER_AGENT, &self.user_agent)
            .send()
            .await?;
        let status = resp.status().as_u16();
        let headers = resp.headers().clone();
        let body = resp.bytes().await?;

        if status != 200 && status != 404 {
            return Err(Self::api_error(status, &headers, &body, &url));
        }
        if let Some(state) = headers
            .get("x-mcapi-state")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.trim().to_ascii_lowercase())
        {
            match state.as_str() {
                "online" => return Ok(ServerState::Online),
                "stale" => return Ok(ServerState::Stale),
                "offline" => return Ok(ServerState::Offline),
                _ => {}
            }
        }
        Ok(if status == 200 {
            ServerState::Online
        } else {
            ServerState::Offline
        })
    }

    /// Calls `GET /text/{address}/{field}`.
    ///
    /// Returns `Ok(None)` when the server is online but did not report that field (`"unavailable"`).
    /// Returns `Err(Error::Api { status: 404, .. })` when the server is offline (except
    /// [`TextField::Online`], which returns `Ok(Some("false"))`).
    pub async fn text_field(
        &self,
        address: &str,
        field: TextField,
        options: &ModeOptions,
    ) -> Result<Option<String>> {
        let addr = Self::clean_address(address)?;
        let mut query = Vec::new();
        Self::apply_mode_query(
            &mut query,
            options.edition,
            options.legacy,
            options.bedrock,
        )?;
        let url = self.endpoint_url(&["text", addr, field.as_str()], &query)?;
        let resp = self
            .http
            .get(url.clone())
            .header(ACCEPT, "text/plain")
            .header(USER_AGENT, &self.user_agent)
            .send()
            .await?;
        let status = resp.status().as_u16();
        let headers = resp.headers().clone();
        let body = resp.bytes().await?;

        if status == 200 {
            return Ok(Some(String::from_utf8_lossy(&body).into_owned()));
        }
        if status == 404 && String::from_utf8_lossy(&body).trim() == "unavailable" {
            return Ok(None);
        }
        Err(Self::api_error(status, &headers, &body, &url))
    }

    /// Calls `POST /status/bulk` with 1 to 50 targets.
    pub async fn bulk_status(&self, targets: &[BulkTarget]) -> Result<BulkStatusResponse> {
        if targets.is_empty() || targets.len() > MAX_BULK_TARGETS {
            return Err(Error::InvalidInput(format!(
                "targets must contain between 1 and {MAX_BULK_TARGETS} entries"
            )));
        }
        let mut cleaned = Vec::with_capacity(targets.len());
        for (i, target) in targets.iter().enumerate() {
            let addr = Self::clean_address(&target.address)
                .map_err(|_| Error::InvalidInput(format!("target[{i}] has an empty address")))?;
            if target.bedrock == Some(true) && target.legacy == Some(true) {
                return Err(Error::InvalidInput(format!(
                    "target[{i}] cannot set both legacy and bedrock"
                )));
            }
            cleaned.push(BulkTarget {
                address: addr.to_string(),
                bedrock: target.bedrock,
                legacy: target.legacy,
            });
        }

        let url = self.endpoint_url(&["status", "bulk"], &[])?;
        let resp = self
            .http
            .post(url.clone())
            .header(ACCEPT, "application/json")
            .header(USER_AGENT, &self.user_agent)
            .json(&json!({ "servers": cleaned }))
            .send()
            .await?;
        let status = resp.status().as_u16();
        let headers = resp.headers().clone();
        let body = resp.bytes().await?;
        if !(200..300).contains(&status) {
            return Err(Self::api_error(status, &headers, &body, &url));
        }
        Ok(serde_json::from_slice(&body)?)
    }

    /// Calls `GET /history/{address}`.
    pub async fn history(
        &self,
        address: &str,
        options: &HistoryOptions,
    ) -> Result<HistoryResponse> {
        let addr = Self::clean_address(address)?;
        let mut query = vec![("period", options.period.as_str().to_string())];
        if options.bedrock {
            query.push(("bedrock", "true".to_string()));
        }
        let url = self.endpoint_url(&["history", addr], &query)?;
        self.get_json(&url).await
    }

    /// Calls `GET /diagnostics/{address}`.
    pub async fn diagnostics(
        &self,
        address: &str,
        edition: Edition,
    ) -> Result<DiagnosticsResponse> {
        let addr = Self::clean_address(address)?;
        if edition == Edition::Auto {
            return Err(Error::InvalidInput(
                "diagnostics edition must be java, bedrock, or legacy".to_string(),
            ));
        }
        let url = self.endpoint_url(
            &["diagnostics", addr],
            &[("edition", edition.as_str().to_string())],
        )?;
        self.get_json(&url).await
    }

    /// Calls `GET /trends`.
    pub async fn trends(&self, options: &TrendsOptions) -> Result<TrendsResponse> {
        let mut query = Vec::new();
        if let Some(limit) = options.limit {
            query.push(("limit", limit.to_string()));
        }
        if let Some(page) = options.page {
            query.push(("page", page.to_string()));
        }
        if let Some(ref cursor) = options.cursor {
            if !cursor.is_empty() {
                query.push(("cursor", cursor.clone()));
            }
        }
        let url = self.endpoint_url(&["trends"], &query)?;
        self.get_json(&url).await
    }

    /// Calls `GET /servers`.
    pub async fn servers(&self, options: &ServersOptions) -> Result<ServersResponse> {
        let mut query = Vec::new();
        if let Some(limit) = options.limit {
            query.push(("limit", limit.to_string()));
        }
        if let Some(page) = options.page {
            query.push(("page", page.to_string()));
        }
        if let Some(ref cursor) = options.cursor {
            if !cursor.is_empty() {
                query.push(("cursor", cursor.clone()));
            }
        }
        if let Some(edition) = options.edition {
            query.push(("edition", edition.as_str().to_string()));
        }
        if let Some(ref status) = options.status {
            if !status.is_empty() {
                query.push(("status", status.clone()));
            }
        }
        if let Some(min_players) = options.min_players {
            query.push(("min_players", min_players.to_string()));
        }
        if let Some(max_age) = options.max_snapshot_age {
            query.push(("max_snapshot_age", max_age.to_string()));
        }
        if let Some(ref sort) = options.sort {
            if !sort.is_empty() {
                query.push(("sort", sort.clone()));
            }
        }
        let url = self.endpoint_url(&["servers"], &query)?;
        self.get_json(&url).await
    }

    /// Calls `GET /stats`.
    pub async fn stats(&self) -> Result<StatsResponse> {
        let url = self.endpoint_url(&["stats"], &[])?;
        self.get_json(&url).await
    }

    /// Calls `GET /service-status`.
    pub async fn service_status(&self) -> Result<Value> {
        let url = self.endpoint_url(&["service-status"], &[])?;
        self.get_json(&url).await
    }

    /// Builds a `GET /icon/dynamic` URL.
    pub fn icon_url(&self, address: &str, options: &IconOptions) -> Result<Url> {
        let addr = Self::clean_address(address)?;
        let mut query = vec![("address", addr.to_string())];
        if let Some(size) = options.size {
            query.push(("size", size.to_string()));
        }
        if let Some(ref format) = options.format {
            if !format.is_empty() {
                query.push(("format", format.clone()));
            }
        }
        if options.bedrock {
            query.push(("bedrock", "true".to_string()));
        }
        if options.legacy {
            query.push(("legacy", "true".to_string()));
        }
        self.endpoint_url(&["icon", "dynamic"], &query)
    }

    /// Downloads the icon image bytes from `/icon/dynamic`.
    pub async fn icon_bytes(&self, address: &str, options: &IconOptions) -> Result<Vec<u8>> {
        let url = self.icon_url(address, options)?;
        self.get_bytes(&url).await
    }

    /// Builds a `GET /icon/sharp` URL.
    pub fn sharp_icon_url(&self, address: &str, options: &IconOptions) -> Result<Url> {
        let addr = Self::clean_address(address)?;
        let mut query = vec![("address", addr.to_string())];
        if let Some(size) = options.size {
            query.push(("size", size.to_string()));
        }
        if options.bedrock {
            query.push(("bedrock", "true".to_string()));
        }
        if options.legacy {
            query.push(("legacy", "true".to_string()));
        }
        self.endpoint_url(&["icon", "sharp"], &query)
    }

    /// Builds a `GET /banner/{address}` PNG banner URL.
    pub fn banner_url(&self, address: &str, options: &BannerOptions) -> Result<Url> {
        let addr = Self::clean_address(address)?;
        let mut query = Vec::new();
        if let Some(ref style) = options.style {
            query.push(("style", style.clone()));
        }
        if let Some(ref size) = options.size {
            query.push(("size", size.clone()));
        }
        if let Some(ref color) = options.text_color {
            query.push(("textColor", color.clone()));
        }
        if let Some(ref color) = options.accent_color {
            query.push(("accentColor", color.clone()));
        }
        if let Some(ref radius) = options.border_radius {
            query.push(("borderRadius", radius.clone()));
        }
        if let Some(val) = options.show_favicon {
            query.push(("showFavicon", val.to_string()));
        }
        if let Some(val) = options.show_motd {
            query.push(("showMotd", val.to_string()));
        }
        if let Some(val) = options.show_ping {
            query.push(("showPing", val.to_string()));
        }
        if options.transparent {
            query.push(("transparent", "true".to_string()));
        }
        if options.bedrock {
            query.push(("bedrock", "true".to_string()));
        }
        if options.legacy {
            query.push(("legacy", "true".to_string()));
        }
        if let Some(ref lang) = options.lang {
            query.push(("lang", lang.clone()));
        }
        self.endpoint_url(&["banner", addr], &query)
    }

    /// Downloads the PNG banner bytes from `/banner/{address}`.
    pub async fn banner_bytes(&self, address: &str, options: &BannerOptions) -> Result<Vec<u8>> {
        let url = self.banner_url(address, options)?;
        self.get_bytes(&url).await
    }

    /// Builds a `GET /banner/motd` URL.
    pub fn motd_banner_url(&self, motd: &str, options: &MotdBannerOptions) -> Result<Url> {
        let trimmed = motd.trim();
        if trimmed.is_empty() {
            return Err(Error::InvalidInput(
                "motd must be a non-empty string".to_string(),
            ));
        }
        let mut query = vec![("motd", trimmed.to_string())];
        if let Some(ref color) = options.text_color {
            query.push(("textColor", color.clone()));
        }
        if let Some(ref color) = options.accent_color {
            query.push(("accentColor", color.clone()));
        }
        self.endpoint_url(&["banner", "motd"], &query)
    }

    /// Builds a `GET /badge/{address}` SVG badge URL.
    pub fn badge_url(&self, address: &str, options: &ModeOptions) -> Result<Url> {
        let addr = Self::clean_address(address)?;
        let mut query = Vec::new();
        Self::apply_mode_query(
            &mut query,
            options.edition,
            options.legacy,
            options.bedrock,
        )?;
        self.endpoint_url(&["badge", addr], &query)
    }

    /// Downloads the SVG badge bytes from `/badge/{address}`.
    pub async fn badge_bytes(&self, address: &str, options: &ModeOptions) -> Result<Vec<u8>> {
        let url = self.badge_url(address, options)?;
        self.get_bytes(&url).await
    }

    /// Builds an embeddable HTML widget URL (`/widget/{size}/{address}`).
    pub fn widget_url(
        &self,
        address: &str,
        size: &str,
        theme: &str,
        extra: &HashMap<String, String>,
    ) -> Result<Url> {
        let addr = Self::clean_address(address)?;
        let normalized_size = match size {
            "small" => "small",
            "normal" | "medium" => "normal",
            _ => "large",
        };
        let normalized_theme = if theme == "light" { "light" } else { "dark" };
        let mut query: Vec<(&str, String)> = vec![("theme", normalized_theme.to_string())];
        let mut keys: Vec<&String> = extra.keys().collect();
        keys.sort();
        for key in keys {
            if let Some(val) = extra.get(key) {
                if !val.is_empty() {
                    query.push((key.as_str(), val.clone()));
                }
            }
        }
        self.endpoint_url(&["widget", normalized_size, addr], &query)
    }

    async fn get_json<T: for<'de> Deserialize<'de>>(&self, url: &Url) -> Result<T> {
        let resp = self
            .http
            .get(url.clone())
            .header(ACCEPT, "application/json")
            .header(USER_AGENT, &self.user_agent)
            .send()
            .await?;
        let status = resp.status().as_u16();
        let headers = resp.headers().clone();
        let body = resp.bytes().await?;
        if !(200..300).contains(&status) {
            return Err(Self::api_error(status, &headers, &body, url));
        }
        Ok(serde_json::from_slice(&body)?)
    }

    async fn get_bytes(&self, url: &Url) -> Result<Vec<u8>> {
        let resp = self
            .http
            .get(url.clone())
            .header(ACCEPT, "*/*")
            .header(USER_AGENT, &self.user_agent)
            .send()
            .await?;
        let status = resp.status().as_u16();
        let headers = resp.headers().clone();
        let body = resp.bytes().await?;
        if !(200..300).contains(&status) {
            return Err(Self::api_error(status, &headers, &body, url));
        }
        Ok(body.to_vec())
    }
}
