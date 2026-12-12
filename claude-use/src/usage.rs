//! Reads the usage limits from the endpoint behind Claude Code's `/usage` screen.

use std::path::PathBuf;
use std::time::Duration;

use chrono::{DateTime, Utc};
use common::tr;
use serde::Deserialize;

const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";

/// One usage window. `utilization` goes from 0 to 100.
#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Limit {
    pub utilization: f64,
    pub resets_at: Option<String>,
}

impl Limit {
    /// Parsed reset instant, if the API sent a valid one.
    pub fn reset_time(&self) -> Option<DateTime<Utc>> {
        let s = self.resets_at.as_deref()?;
        DateTime::parse_from_rfc3339(s).ok().map(|t| t.with_timezone(&Utc))
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
pub struct Usage {
    pub five_hour: Option<Limit>,
    pub seven_day: Option<Limit>,
    pub seven_day_opus: Option<Limit>,
    pub seven_day_sonnet: Option<Limit>,
}

/// Why the usage could not be read. Translated when shown, so it follows a
/// language change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageError {
    NoCredentials,
    BadCredentials,
    NotLoggedIn,
    Expired,
    Offline,
    RateLimited,
    Http(u16),
    BadReply,
}

impl std::fmt::Display for UsageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            UsageError::NoCredentials => tr("credenciais não encontradas", "credentials not found"),
            UsageError::BadCredentials => tr("credenciais inválidas", "invalid credentials"),
            UsageError::NotLoggedIn => tr("faça login no Claude Code", "log in to Claude Code"),
            UsageError::Expired => tr(
                "token vencido: abra o Claude Code (`claude`) para renovar",
                "token expired: open Claude Code (`claude`) to renew it",
            ),
            UsageError::Offline => tr("sem conexão", "no connection"),
            UsageError::RateLimited => tr("limite de requisições (429)", "rate limited (429)"),
            UsageError::Http(code) => return write!(f, "{} {code}", tr("erro HTTP", "HTTP error")),
            UsageError::BadReply => tr("resposta inválida", "invalid response"),
        };
        f.write_str(s)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct OAuth {
    #[serde(default)]
    access_token: String,
    /// Unix time in milliseconds.
    #[serde(default)]
    expires_at: i64,
    #[serde(default)]
    subscription_type: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Credentials {
    claude_ai_oauth: Option<OAuth>,
}

/// A token this close to its expiry is treated as expired.
const EXPIRY_MARGIN_MS: i64 = 60 * 1000;

/// `.credentials.json` that Claude Code keeps up to date.
fn credentials_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR") {
        return PathBuf::from(dir).join(".credentials.json");
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
    PathBuf::from(home).join(".claude").join(".credentials.json")
}

/// Reads the token on every refresh, so a token renewed by Claude Code is
/// picked up. claude-use never renews or writes the token itself: Anthropic
/// allows these credentials only in its own apps, so only Claude Code
/// changes them.
fn load_credentials() -> Result<OAuth, UsageError> {
    let data = std::fs::read_to_string(credentials_path()).map_err(|_| UsageError::NoCredentials)?;
    let c: Credentials = serde_json::from_str(&data).map_err(|_| UsageError::BadCredentials)?;
    match c.claude_ai_oauth {
        Some(o) if !o.access_token.is_empty() => Ok(o),
        _ => Err(UsageError::NotLoggedIn),
    }
}

fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

fn get_usage(agent: &ureq::Agent, token: &str) -> Result<Usage, UsageError> {
    match agent
        .get(USAGE_URL)
        .header("Authorization", &format!("Bearer {token}"))
        .header("anthropic-beta", "oauth-2025-04-20")
        .header("Accept", "application/json")
        .header("User-Agent", concat!("claude-use/", env!("CARGO_PKG_VERSION")))
        .call()
    {
        Ok(mut r) => match r.status().as_u16() {
            200 => r.body_mut().read_json::<Usage>().map_err(|_| UsageError::BadReply),
            401 => Err(UsageError::Expired),
            429 => Err(UsageError::RateLimited),
            code => Err(UsageError::Http(code)),
        },
        // Every transport failure (DNS, timeout, refused connection) means "offline".
        Err(_) => Err(UsageError::Offline),
    }
}

/// Result of one refresh: the plan is known even when the call fails.
pub struct Fetched {
    pub plan: String,
    pub usage: Result<Usage, UsageError>,
}

/// Calls the usage endpoint. Blocking: run it off the UI thread.
pub fn fetch() -> Fetched {
    let creds = match load_credentials() {
        Ok(c) => c,
        Err(e) => return Fetched { plan: String::new(), usage: Err(e) },
    };
    let plan = creds.subscription_type.clone();
    // Expired: only Claude Code can renew it, so the call would fail anyway.
    if creds.expires_at > 0 && creds.expires_at - EXPIRY_MARGIN_MS <= now_ms() {
        return Fetched { plan, usage: Err(UsageError::Expired) };
    }
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .into();
    Fetched { plan, usage: get_usage(&agent, &creds.access_token) }
}

/// Display name of the subscription type.
pub fn plan_label(plan: &str) -> String {
    match plan {
        "team" => tr("Equipe", "Team").into(),
        "pro" => "Pro".into(),
        "max" => "Max".into(),
        "enterprise" => "Enterprise".into(),
        other => other.into(),
    }
}

/// Time left until `at`, such as "2 h 10 min" or "3 d 4 h". `None` when unknown.
pub fn reset_text(at: Option<DateTime<Utc>>, now: DateTime<Utc>) -> Option<String> {
    let at = at?;
    let secs = (at - now).num_seconds();
    if secs <= 0 {
        return Some(tr("reiniciando…", "resetting…").into());
    }
    // Round to the nearest minute; under 30 s left still shows "1 min".
    let mins = ((secs + 30) / 60).max(1);
    let (d, h, m) = (mins / (24 * 60), (mins / 60) % 24, mins % 60);
    Some(match (d, h) {
        (d, 0) if d > 0 => format!("{d} d"),
        (d, h) if d > 0 => format!("{d} d {h} h"),
        (_, h) if h > 0 => format!("{h} h {m} min"),
        _ => format!("{m} min"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use common::Lang;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 26, 12, 0, 0).unwrap()
    }

    #[test]
    fn reset_text_formats() {
        Lang::En.set();
        let n = now();
        let at = |s: i64| Some(n + chrono::Duration::seconds(s));
        assert_eq!(reset_text(None, n), None);
        assert_eq!(reset_text(at(-60), n).unwrap(), "resetting…");
        assert_eq!(reset_text(at(10), n).unwrap(), "1 min");
        assert_eq!(reset_text(at(42 * 60), n).unwrap(), "42 min");
        assert_eq!(reset_text(at(4 * 3600 + 8 * 60), n).unwrap(), "4 h 8 min");
        assert_eq!(reset_text(at(3 * 86400), n).unwrap(), "3 d");
        assert_eq!(reset_text(at(6 * 86400 + 18 * 3600), n).unwrap(), "6 d 18 h");
        Lang::PtBr.set();
    }

    #[test]
    fn parses_reset_time() {
        let l = Limit { utilization: 1.0, resets_at: Some("2026-09-28T15:00:00.123456+00:00".into()) };
        let t = l.reset_time().unwrap();
        assert_eq!(t, Utc.with_ymd_and_hms(2026, 9, 28, 15, 0, 0).unwrap() + chrono::Duration::microseconds(123456));
        let bad = Limit { utilization: 1.0, resets_at: Some("not a date".into()) };
        assert_eq!(bad.reset_time(), None);
    }

    #[test]
    fn parses_api_reply() {
        let json = r#"{"five_hour":{"utilization":45.0,"resets_at":"2026-11-26T14:00:00Z"},
                       "seven_day":{"utilization":30.5,"resets_at":null},
                       "seven_day_opus":null,"extra":1}"#;
        let u: Usage = serde_json::from_str(json).unwrap();
        assert_eq!(u.five_hour.unwrap().utilization, 45.0);
        assert_eq!(u.seven_day.unwrap().resets_at, None);
        assert_eq!(u.seven_day_opus, None);
        assert_eq!(u.seven_day_sonnet, None);
    }
}
