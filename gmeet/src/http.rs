//! HTTP client shared by the Google calls.

use std::time::Duration;

/// Agent with a 30 s timeout that returns 4xx/5xx replies as normal
/// responses, so callers can read the status code and the error body.
pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .into()
}
