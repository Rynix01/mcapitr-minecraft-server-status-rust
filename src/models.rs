use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Minecraft server protocol edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edition {
    /// Modern Java Edition (1.7+).
    Java,
    /// Bedrock Edition (RakNet UDP and NetherNet HTTPS/HTTP `/v1/join`).
    Bedrock,
    /// Legacy Java Edition (< 1.7).
    Legacy,
    /// Automatic Java/Bedrock detection.
    Auto,
}

impl Edition {
    /// Returns the query-parameter string for this edition.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Java => "java",
            Self::Bedrock => "bedrock",
            Self::Legacy => "legacy",
            Self::Auto => "auto",
        }
    }
}

/// High-level state returned by [`crate::Client::simple_status`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServerState {
    /// Server answered online.
    Online,
    /// Serving the last known online result while an outage is not yet confirmed.
    Stale,
    /// Server is offline or unreachable.
    Offline,
}

/// Single plain-text field supported by `/text/{address}/{field}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextField {
    /// `"true"` or `"false"`.
    Online,
    /// Online player count.
    Players,
    /// Maximum player slots.
    MaxPlayers,
    /// Server version name.
    Version,
    /// Protocol version number.
    Protocol,
    /// Clean plain-text MOTD.
    Motd,
    /// Round-trip latency in milliseconds.
    Ping,
}

impl TextField {
    /// Returns the path segment for this field.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Players => "players",
            Self::MaxPlayers => "max_players",
            Self::Version => "version",
            Self::Protocol => "protocol",
            Self::Motd => "motd",
            Self::Ping => "ping",
        }
    }
}

/// Observation period for `/history/{address}`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HistoryPeriod {
    /// Last 24 hours.
    #[default]
    H24,
    /// Last 7 days.
    D7,
    /// Last 30 days.
    D30,
}

impl HistoryPeriod {
    /// Returns the API query value (`24h`, `7d`, or `30d`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::H24 => "24h",
            Self::D7 => "7d",
            Self::D30 => "30d",
        }
    }
}

/// Edition selection for plain-text and badge endpoints.
#[derive(Debug, Clone, Default)]
pub struct ModeOptions {
    /// Explicit edition (`java`, `bedrock`, `legacy`, `auto`).
    pub edition: Option<Edition>,
    /// Legacy Java flag (cannot be combined with `edition` or `bedrock: Some(true)`).
    pub legacy: Option<bool>,
    /// Bedrock flag (cannot be combined with `edition` or `legacy: Some(true)`).
    pub bedrock: Option<bool>,
}

/// Query options for [`crate::Client::server_status`].
#[derive(Debug, Clone, Default)]
pub struct StatusOptions {
    /// Explicit edition (`java`, `bedrock`, `legacy`, `auto`).
    pub edition: Option<Edition>,
    /// Legacy Java flag.
    pub legacy: Option<bool>,
    /// Bedrock flag.
    pub bedrock: Option<bool>,
    /// Request Java UDP Query metadata (`software`, `plugins`, `query_data`).
    pub query: bool,
    /// Separate UDP Query port (1..=65535). Setting this automatically enables `query=true`.
    pub query_port: Option<u16>,
    /// Optional subset of response fields (`fields=online,players,version`).
    pub fields: Vec<String>,
}

/// Options for [`crate::Client::history`].
#[derive(Debug, Clone, Default)]
pub struct HistoryOptions {
    /// Time window (`24h`, `7d`, `30d`).
    pub period: HistoryPeriod,
    /// Query Bedrock history instead of Java.
    pub bedrock: bool,
}

/// One server entry in a [`crate::Client::bulk_status`] request.
#[derive(Debug, Clone, Serialize)]
pub struct BulkTarget {
    /// Public hostname or `host:port`.
    pub address: String,
    /// Optional Bedrock flag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bedrock: Option<bool>,
    /// Optional Legacy Java flag.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub legacy: Option<bool>,
}

impl BulkTarget {
    /// Creates a standard Java target.
    pub fn java(address: impl Into<String>) -> Self {
        Self {
            address: address.into(),
            bedrock: None,
            legacy: None,
        }
    }

    /// Creates a Bedrock target.
    pub fn bedrock(address: impl Into<String>) -> Self {
        Self {
            address: address.into(),
            bedrock: Some(true),
            legacy: None,
        }
    }
}

/// Options for [`crate::Client::trends`].
#[derive(Debug, Clone, Default)]
pub struct TrendsOptions {
    /// Maximum servers per page.
    pub limit: Option<u32>,
    /// 1-based page number (up to 100).
    pub page: Option<u32>,
    /// Optional pagination cursor.
    pub cursor: Option<String>,
}

/// Options for [`crate::Client::servers`].
#[derive(Debug, Clone, Default)]
pub struct ServersOptions {
    /// Maximum servers per page.
    pub limit: Option<u32>,
    /// 1-based page number (up to 100).
    pub page: Option<u32>,
    /// Optional pagination cursor.
    pub cursor: Option<String>,
    /// Optional edition filter (`java` or `bedrock`).
    pub edition: Option<Edition>,
    /// Optional status filter (`online` or `offline`).
    pub status: Option<String>,
    /// Optional minimum online player count.
    pub min_players: Option<u32>,
    /// Optional maximum snapshot age in seconds.
    pub max_snapshot_age: Option<u32>,
    /// Optional sort field.
    pub sort: Option<String>,
}

/// Options for `/icon/dynamic` and `/icon/sharp` URL builders.
#[derive(Debug, Clone, Default)]
pub struct IconOptions {
    /// Square output size in pixels.
    pub size: Option<u32>,
    /// Output format (`"png"` or `"webp"`, dynamic icon only).
    pub format: Option<String>,
    /// Bedrock flag.
    pub bedrock: bool,
    /// Legacy Java flag.
    pub legacy: bool,
}

/// Options for `/banner/{address}` PNG banner URLs.
#[derive(Debug, Clone, Default)]
pub struct BannerOptions {
    /// Banner template (`"modern"`, `"classic"`, or `"panorama"`).
    pub style: Option<String>,
    /// Banner size (`"small"`, `"normal"`, or `"large"`).
    pub size: Option<String>,
    /// Hex text color (e.g. `"#FFFFFF"`).
    pub text_color: Option<String>,
    /// Hex accent color (e.g. `"#10B981"`).
    pub accent_color: Option<String>,
    /// Corner radius multiplier.
    pub border_radius: Option<String>,
    /// Show server icon.
    pub show_favicon: Option<bool>,
    /// Show MOTD.
    pub show_motd: Option<bool>,
    /// Show ping latency.
    pub show_ping: Option<bool>,
    /// Omit card backdrop and frame.
    pub transparent: bool,
    /// Bedrock flag.
    pub bedrock: bool,
    /// Legacy Java flag.
    pub legacy: bool,
    /// Label language (`"en"`, `"tr"`, `"de"`, or `"es"`).
    pub lang: Option<String>,
}

/// Options for `/banner/motd` URLs.
#[derive(Debug, Clone, Default)]
pub struct MotdBannerOptions {
    /// Hex text color.
    pub text_color: Option<String>,
    /// Hex accent color.
    pub accent_color: Option<String>,
}

/// Response from `GET /status`.
#[derive(Debug, Clone, Deserialize)]
pub struct HealthResponse {
    /// Health indicator (e.g. `"ok"`).
    pub status: String,
    /// Optional server timestamp.
    pub timestamp: Option<String>,
    /// Optional uptime value.
    pub uptime: Option<Value>,
}

/// Normalized query parameters echoed by `/status/{address}`.
#[derive(Debug, Clone, Deserialize)]
pub struct QueryMeta {
    /// Queried hostname.
    pub host: String,
    /// Effective port.
    pub port: u16,
    /// Whether legacy protocol was requested.
    #[serde(default)]
    pub legacy: bool,
    /// Whether Bedrock protocol was requested.
    #[serde(default)]
    pub bedrock: bool,
    /// Normalized edition string.
    pub edition: Option<String>,
    /// `true` when a Minecraft 26.4 `id@host` connection ID was used.
    #[serde(default)]
    pub connection_id: bool,
}

/// Resolved IP address and port that answered the probe.
#[derive(Debug, Clone, Deserialize)]
pub struct TargetEndpoint {
    /// Public IPv4 address.
    pub ip: String,
    /// Effective TCP/UDP port.
    pub port: u16,
}

/// Resolved `_minecraft._tcp` SRV record.
#[derive(Debug, Clone, Deserialize)]
pub struct SrvRecord {
    /// Target hostname from the SRV record.
    pub host: String,
    /// Target port from the SRV record.
    pub port: u16,
}

/// Server version and protocol number.
#[derive(Debug, Clone, Deserialize)]
pub struct VersionInfo {
    /// Reported version string.
    pub name: String,
    /// Protocol number.
    pub protocol: i32,
}

/// Single entry in the Java player sample list.
#[derive(Debug, Clone, Deserialize)]
pub struct PlayerSample {
    /// Player name or custom status line.
    pub name: String,
    /// Player UUID (may be all-zeros for custom text lines).
    pub id: String,
}

/// Player counts and optional sample list.
#[derive(Debug, Clone, Deserialize)]
pub struct PlayersInfo {
    /// Currently online player count.
    pub online: i64,
    /// Reported maximum player capacity.
    pub max: i64,
    /// Optional sample list of players.
    #[serde(default)]
    pub sample: Vec<PlayerSample>,
}

/// Message of the Day in raw, clean, and sanitized HTML forms.
#[derive(Debug, Clone, Deserialize)]
pub struct MotdInfo {
    /// Raw MOTD with Minecraft `§` formatting codes.
    pub raw: Option<String>,
    /// Plain-text MOTD without formatting codes.
    pub clean: Option<String>,
    /// Sanitized HTML MOTD.
    pub html: Option<String>,
    /// Raw MOTD split into lines.
    #[serde(default)]
    pub raw_lines: Vec<String>,
    /// Clean MOTD split into lines.
    #[serde(default)]
    pub clean_lines: Vec<String>,
    /// Sanitized HTML MOTD split into lines.
    #[serde(default)]
    pub html_lines: Vec<String>,
}

/// Forge mod entry with optional version.
#[derive(Debug, Clone, Deserialize)]
pub struct ModDetail {
    /// Mod identifier.
    pub id: String,
    /// Optional version string.
    pub version: Option<String>,
}

/// Player data returned by Java UDP Query.
#[derive(Debug, Clone, Deserialize)]
pub struct JavaQueryPlayers {
    /// Reported online count.
    pub online: Option<i64>,
    /// Reported max count.
    pub max: Option<i64>,
    /// Full player name list (up to 1000 names).
    #[serde(default)]
    pub list: Vec<String>,
}

/// Full Java UDP Query metadata (`query=true`).
#[derive(Debug, Clone, Deserialize)]
pub struct JavaQueryData {
    /// UDP port queried.
    pub port: u16,
    /// World/map name.
    pub map: Option<String>,
    /// Game type (e.g. `SMP`).
    pub game_type: Option<String>,
    /// Game ID (e.g. `MINECRAFT`).
    pub game_id: Option<String>,
    /// Query-reported version.
    pub version: Option<String>,
    /// Query-reported player list.
    pub players: Option<JavaQueryPlayers>,
}

/// Full server status returned by `GET /status/{address}` (both HTTP 200 online and HTTP 404 offline).
#[derive(Debug, Clone, Deserialize)]
pub struct ServerStatus {
    /// Normalized query details.
    pub query: Option<QueryMeta>,
    /// Internal catalog ID (omitted for unlisted `id@host` queries).
    pub server_id: Option<i64>,
    /// Resolved IP address.
    pub ip_address: Option<String>,
    /// Approximate ISO country code of the IP address (local GeoIP).
    pub ip_country: Option<String>,
    /// Whether the IP answered an ICMP echo probe.
    #[serde(default)]
    pub icmp: bool,
    /// Whether the server is online.
    pub online: bool,
    /// Whether this response is serving the last known online observation.
    #[serde(default)]
    pub stale: bool,
    /// Reason why a stale response is being served.
    pub stale_reason: Option<String>,
    /// Error summary when offline.
    pub error: Option<String>,
    /// Machine-readable failure reason code when offline or stale.
    pub reason_code: Option<String>,
    /// ISO-8601 timestamp of the observation.
    pub checked_at: Option<String>,
    /// ISO-8601 timestamp of the last successful observation.
    pub observed_at: Option<String>,
    /// ISO-8601 timestamp of the most recent probe attempt.
    pub last_attempt_at: Option<String>,
    /// ISO-8601 timestamp when the cached entry expires.
    pub cache_expires_at: Option<String>,
    /// Resolved IP and port.
    pub target: Option<TargetEndpoint>,
    /// Resolved SRV record if one was used.
    #[serde(rename = "srvRecord")]
    pub srv_record: Option<SrvRecord>,
    /// Reported version info.
    pub version: Option<VersionInfo>,
    /// Reported player info.
    pub players: Option<PlayersInfo>,
    /// Reported MOTD.
    pub motd: Option<MotdInfo>,
    /// Base64 PNG/WebP data URI favicon when published by the server.
    pub favicon: Option<String>,
    /// Probe latency in milliseconds measured from MCAPI.TR's European probe node.
    #[serde(rename = "roundTripLatency")]
    pub round_trip_latency: Option<i64>,
    /// Latency measurement method (`"ping"` or `"connect"`).
    pub latency_source: Option<String>,
    /// Bedrock transport (`"raknet"`, `"https"`, or `"http"` for NetherNet `/v1/join`).
    pub transport: Option<String>,
    /// Bedrock server GUID (when RakNet answered).
    #[serde(rename = "serverGUID")]
    pub server_guid: Option<String>,
    /// Bedrock game mode.
    #[serde(rename = "gameMode")]
    pub game_mode: Option<String>,
    /// Bedrock edition string (e.g. `MCPE`).
    pub edition: Option<String>,
    /// Server software reported via Java Query.
    pub software: Option<String>,
    /// Plugin list reported via Java Query.
    #[serde(default)]
    pub plugins: Vec<String>,
    /// Forge mod IDs.
    #[serde(default)]
    pub mods: Vec<String>,
    /// Forge mods with versions (`FML1/2/3`).
    #[serde(default)]
    pub mod_details: Vec<ModDetail>,
    /// Full Java UDP Query metadata.
    pub query_data: Option<JavaQueryData>,
    /// Minecraft 26.4 `status-contact-details` string (up to 512 characters).
    pub contact: Option<String>,
}

/// One item in [`BulkStatusResponse`].
#[derive(Debug, Clone, Deserialize)]
pub struct BulkStatusItem {
    /// Queried server address.
    pub address: String,
    /// Per-item HTTP status code (`200` online, `404` offline, `400` invalid).
    pub status_code: u16,
    /// Decoded server status when available.
    pub data: Option<ServerStatus>,
}

/// Response from `POST /status/bulk`.
#[derive(Debug, Clone, Deserialize)]
pub struct BulkStatusResponse {
    /// Total count of returned items.
    pub count: Option<usize>,
    /// Results list.
    #[serde(default)]
    pub results: Vec<BulkStatusItem>,
    /// Alternate `data` envelope if present.
    #[serde(default)]
    pub data: Vec<BulkStatusItem>,
}

/// Response from `GET /history/{address}`.
#[derive(Debug, Clone, Deserialize)]
pub struct HistoryResponse {
    /// Recorded observation points and summary payload.
    pub data: Value,
}

/// One step in a [`DiagnosticsData`] report.
#[derive(Debug, Clone, Deserialize)]
pub struct DiagnosticStep {
    /// Step ID (`dns`, `srv`, `transport`, `protocol`).
    pub id: String,
    /// Step outcome (`ok`, `warning`, `failed`, `unknown`, `skipped`).
    pub state: String,
    /// Machine-readable result code.
    pub code: String,
    /// Optional structured step details.
    pub details: Option<HashMap<String, Value>>,
}

/// Payload inside [`DiagnosticsResponse`].
#[derive(Debug, Clone, Deserialize)]
pub struct DiagnosticsData {
    /// Queried server address.
    pub address: String,
    /// Edition checked.
    pub edition: String,
    /// Overall reachability state.
    pub state: String,
    /// Total probe duration in milliseconds.
    pub duration_ms: i64,
    /// Resolved target endpoint.
    pub target: Option<TargetEndpoint>,
    /// Ordered list of diagnostic steps.
    #[serde(default)]
    pub steps: Vec<DiagnosticStep>,
    /// Optional server summary when reachable.
    pub server: Option<HashMap<String, Value>>,
}

/// Response from `GET /diagnostics/{address}`.
#[derive(Debug, Clone, Deserialize)]
pub struct DiagnosticsResponse {
    /// Diagnostic report.
    pub data: DiagnosticsData,
}

/// Ranked server returned by `GET /trends`.
#[derive(Debug, Clone, Deserialize)]
pub struct TrendServer {
    /// Server address.
    pub address: String,
    /// Hostname.
    pub hostname: Option<String>,
    /// Port.
    pub port: Option<u16>,
    /// Edition (`java` or `bedrock`).
    pub edition: Option<String>,
    /// Whether the server was online at the last check.
    #[serde(default)]
    pub online: bool,
    /// Online player count.
    #[serde(default)]
    pub players_online: i64,
    /// Max player count.
    #[serde(default)]
    pub players_max: i64,
    /// Version string.
    pub version: Option<String>,
    /// Computed trend score.
    pub trend_score: Option<f64>,
}

/// Response from `GET /trends`.
#[derive(Debug, Clone, Deserialize)]
pub struct TrendsResponse {
    /// Ranked servers.
    #[serde(default)]
    pub data: Vec<TrendServer>,
    /// Optional pagination metadata.
    pub pagination: Option<HashMap<String, Value>>,
}

/// Response from `GET /servers`.
#[derive(Debug, Clone, Deserialize)]
pub struct ServersResponse {
    /// Saved server catalog entries.
    #[serde(default)]
    pub data: Vec<Value>,
    /// Optional pagination metadata.
    pub pagination: Option<HashMap<String, Value>>,
}

/// Response from `GET /stats`.
#[derive(Debug, Clone, Deserialize)]
pub struct StatsResponse {
    /// Nested `data` object when returned inside a wrapper.
    pub data: Option<HashMap<String, Value>>,
    /// Any top-level fields.
    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}
