# mcapitr (Rust)

Official asynchronous Rust client for the [MCAPI.TR](https://mcapi.tr) Minecraft Server Status API.

- Free, no API key required (500 status requests/min per IP)
- Supports Java, Legacy Java (< 1.7), Bedrock (RakNet & **NetherNet** `/v1/join`), Forge mods, Java UDP Query (`query=true`), and **Minecraft 26.4** (`allowed-connection-ids` via `id@host` and `status-contact-details`)
- Covers status, bulk status (up to 50 targets), plain-text (`/simple`, `/text`), history, DNS/SRV diagnostics, trends, saved catalog, stats, and media/widget URL builders
- Uses `rustls-tls` by default (no OpenSSL system dependency) and `#![forbid(unsafe_code)]`

## Install

```bash
cargo add mcapitr tokio --features tokio/macros,tokio/rt-multi-thread
```

## Quick start

```rust
use mcapitr::{Client, Edition, StatusOptions};

#[tokio::main]
async fn main() -> Result<(), mcapitr::Error> {
    let client = Client::new()?;

    // Java server status
    let status = client
        .server_status("mc.hypixel.net", &StatusOptions::default())
        .await?;
    if status.online {
        if let Some(players) = status.players {
            println!("Online: {}/{} players", players.online, players.max);
        }
    }

    // Bedrock (RakNet + NetherNet HTTPS/HTTP /v1/join)
    let bedrock = client
        .server_status(
            "oyna.erilanetwork.com:19132",
            &StatusOptions {
                edition: Some(Edition::Bedrock),
                ..Default::default()
            },
        )
        .await?;
    println!("Bedrock transport: {:?}", bedrock.transport);

    // Java UDP Query (software, plugins, map, player list)
    let queried = client
        .server_status(
            "semivanilla.genmc.net",
            &StatusOptions {
                query: true,
                ..Default::default()
            },
        )
        .await?;
    println!("Plugins: {:?}", queried.plugins);

    // Minecraft 26.4 allowed-connection-ids (stays unlisted, never cached publicly)
    let mc264 = client
        .server_status("team42@play.example.net", &StatusOptions::default())
        .await?;
    println!("Contact: {:?}", mc264.contact);

    Ok(())
}
```

## Documentation

- API docs: https://mcapi.tr/api-docs
- OpenAPI contract: https://mcapi.tr/openapi.json
- Bedrock NetherNet guide: https://mcapi.tr/bedrock-nethernet
- Minecraft 26.4 guide: https://mcapi.tr/minecraft-26-4

## License

MIT — Copyright (c) Nexuby Software Services / MCAPI.TR.
