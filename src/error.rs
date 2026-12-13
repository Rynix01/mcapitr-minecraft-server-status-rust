use thiserror::Error;

/// Errors returned by [`crate::Client`].
#[derive(Debug, Error)]
pub enum Error {
    /// Caller passed an invalid argument (empty address, invalid port, contradictory flags, etc.).
    #[error("invalid input: {0}")]
    InvalidInput(String),

    /// Transport-level HTTP failure (DNS, TLS, timeout, connection reset).
    #[error("http request failed: {0}")]
    Http(#[from] reqwest::Error),

    /// Failed to decode a JSON response from MCAPI.TR.
    #[error("failed to decode JSON response: {0}")]
    Decode(#[from] serde_json::Error),

    /// Failed to construct a request URL.
    #[error("invalid url: {0}")]
    Url(#[from] url::ParseError),

    /// MCAPI.TR returned an HTTP error status (400, 429, 5xx, or offline on `text_field`).
    #[error("MCAPI.TR HTTP {status}: {message}")]
    Api {
        /// HTTP status code returned by the API.
        status: u16,
        /// Human-readable error message from the response body.
        message: String,
        /// Optional machine-readable `reason_code` returned by MCAPI.TR.
        reason_code: Option<String>,
        /// Optional `Retry-After` header value (for example on HTTP 429).
        retry_after: Option<String>,
        /// Request URL that produced the error.
        url: String,
    },
}
