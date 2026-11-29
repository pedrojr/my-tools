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
            UsageError::Expired => {
                tr("sessão expirada: rode `claude` e faça /login", "session expired: run `claude` and /login")
            }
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
    #[serde(default)]
    refresh_token: String,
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

/// Token endpoints used by Claude Code, newest first.
const TOKEN_URLS: [&str; 2] =
    ["https://platform.claude.com/v1/oauth/token", "https://console.anthropic.com/v1/oauth/token"];
/// Public OAuth client id of Claude Code.
const CLIENT_ID: &str = "9d1c250a-e61b-44d9-88ed-5944d1962f5e";
/// Renews the token this long before it expires.
const EXPIRY_MARGIN_MS: i64 = 5 * 60 * 1000;

#[derive(Deserialize)]
struct TokenReply {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: Option<i64>,
}

/// `.credentials.json` that Claude Code keeps up to date.
fn credentials_path() -> PathBuf {
    if let Some(dir) = std::env::var_os("CLAUDE_CONFIG_DIR") {
        return PathBuf::from(dir).join(".credentials.json");
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
    PathBuf::from(home).join(".claude").join(".credentials.json")
}

/// Reads the token on every refresh, so a token renewed by Claude Code is picked up.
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

/// Renews the access token with the refresh token and writes it back to
/// `.credentials.json`, keeping every other field. Claude Code does the same
/// when it runs, but the Claude Desktop app keeps its own login and never
/// touches this file, so the token would stay expired.
fn refresh_token(agent: &ureq::Agent, creds: &mut OAuth) -> Result<(), UsageError> {
    if creds.refresh_token.is_empty() {
        return Err(UsageError::Expired);
    }
    let body = serde_json::json!({
        "grant_type": "refresh_token",
        "refresh_token": creds.refresh_token,
        "client_id": CLIENT_ID,
    });
    let mut reply = None;
    for url in TOKEN_URLS {
        match agent
            .post(url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .header("User-Agent", concat!("claude-use/", env!("CARGO_PKG_VERSION")))
            .send_json(&body)
        {
            Ok(mut r) if r.status().as_u16() == 200 => {
                reply = Some(r.body_mut().read_json::<TokenReply>().map_err(|_| UsageError::BadReply)?);
                break;
            }
            // Endpoint gone: try the next one. The token was not used.
            Ok(r) if r.status().as_u16() == 404 => continue,
            Ok(_) => return Err(UsageError::Expired),
            Err(_) => return Err(UsageError::Offline),
        }
    }
    let t = reply.ok_or(UsageError::Expired)?;

    creds.access_token = t.access_token;
    if let Some(r) = t.refresh_token.filter(|r| !r.is_empty()) {
        creds.refresh_token = r;
    }
    creds.expires_at = now_ms() + t.expires_in.unwrap_or(3600) * 1000;
    save_tokens(creds);
    Ok(())
}

/// Writes the new tokens into `.credentials.json` (temp file + rename).
/// Failing here is not fatal: the token in memory still works this time.
fn save_tokens(creds: &OAuth) {
    let path = credentials_path();
    let Ok(data) = std::fs::read_to_string(&path) else { return };
    let Ok(mut root) = serde_json::from_str::<serde_json::Value>(&data) else { return };
    let Some(o) = root.get_mut("claudeAiOauth").and_then(|o| o.as_object_mut()) else { return };
    o.insert("accessToken".into(), creds.access_token.clone().into());
    o.insert("refreshToken".into(), creds.refresh_token.clone().into());
    o.insert("expiresAt".into(), creds.expires_at.into());
    let Ok(text) = serde_json::to_string(&root) else { return };
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &path).is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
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
    let mut creds = match load_credentials() {
        Ok(c) => c,
        Err(e) => return Fetched { plan: String::new(), usage: Err(e) },
    };
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .http_status_as_error(false)
        .build()
        .into();
    let plan = creds.subscription_type.clone();

    // Expired (or about to): renew first, without spending a 401.
    if creds.expires_at > 0
        && creds.expires_at - EXPIRY_MARGIN_MS <= now_ms()
        && let Err(e) = refresh_token(&agent, &mut creds)
    {
        return Fetched { plan, usage: Err(e) };
    }
    let usage = match get_usage(&agent, &creds.access_token) {
        // Revoked before its expiry date: renew once and try again.
        Err(UsageError::Expired) => {
            refresh_token(&agent, &mut creds).and_then(|_| get_usage(&agent, &creds.access_token))
        }
        other => other,
    };
    Fetched { plan, usage }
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
