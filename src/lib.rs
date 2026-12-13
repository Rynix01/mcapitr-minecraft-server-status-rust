//! Official Rust client for the [MCAPI.TR](https://mcapi.tr) Minecraft Server Status API.
//!
//! # Quick start
//!
//! ```no_run
//! use mcapitr::{Client, StatusOptions};
//!
//! #[tokio::main]
//! async fn main() -> Result<(), mcapitr::Error> {
//!     let client = Client::new()?;
//!     let status = client.server_status("mc.hypixel.net", &StatusOptions::default()).await?;
//!     if status.online {
//!         if let Some(players) = status.players {
//!             println!("Online: {}/{}", players.online, players.max);
//!         }
//!     }
//!     Ok(())
//! }
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod client;
mod error;
mod models;

pub use client::{Client, ClientBuilder, DEFAULT_BASE_URL, DEFAULT_TIMEOUT, MAX_BULK_TARGETS};
pub use error::Error;
pub use models::{
    BannerOptions, BulkStatusItem, BulkStatusResponse, BulkTarget, DiagnosticStep, DiagnosticsData,
    DiagnosticsResponse, Edition, HealthResponse, HistoryOptions, HistoryPeriod, HistoryResponse,
    IconOptions, JavaQueryData, JavaQueryPlayers, ModDetail, ModeOptions, MotdBannerOptions,
    MotdInfo, PlayerSample, PlayersInfo, QueryMeta, ServerState, ServerStatus, ServersOptions,
    ServersResponse, SrvRecord, StatsResponse, StatusOptions, TargetEndpoint, TextField,
    TrendServer, TrendsOptions, TrendsResponse, VersionInfo,
};

/// Result alias using [`Error`].
pub type Result<T> = std::result::Result<T, Error>;
