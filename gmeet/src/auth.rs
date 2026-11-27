//! Google sign-in with the OAuth 2.0 flow for installed apps (loopback
//! redirect with PKCE), token refresh and token storage.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// OAuth client file in the app folder: the JSON downloaded from the Google
/// Cloud console for a client of type "Desktop app".
pub const CREDENTIALS_FILE: &str = "credentials.json";

const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const USERINFO_URL: &str = "https://openidconnect.googleapis.com/v1/userinfo";
const SCOPES: &str =
    "https://www.googleapis.com/auth/calendar.events.readonly https://www.googleapis.com/auth/userinfo.email";

#[derive(Debug)]
pub enum Error {
    /// There is no OAuth client to sign in with.
    NoCredentials,
    /// The user gave up from the menu.
    Cancelled,
    /// Google no longer accepts the refresh token.
    Revoked,
    Other(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NoCredentials => f.write_str("no OAuth client credentials"),
            Error::Cancelled => f.write_str("cancelled"),
            Error::Revoked => f.write_str("the token was revoked"),
            Error::Other(e) => f.write_str(e),
        }
    }
}

fn other(e: impl std::fmt::Display) -> Error {
    Error::Other(e.to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Client {
    pub id: String,
    pub secret: String,
}

/// Reads the OAuth client from `credentials.json` in `dir`, falling back to
/// the client compiled into the binary (`GMEET_OAUTH_CLIENT_ID` and
/// `GMEET_OAUTH_CLIENT_SECRET` at build time).
pub fn load_client(dir: &Path) -> Result<Client, Error> {
    #[derive(Deserialize)]
    struct Installed {
        client_id: String,
        #[serde(default)]
        client_secret: String,
    }
    #[derive(Deserialize)]
    struct File {
        installed: Option<Installed>,
    }
    match std::fs::read_to_string(dir.join(CREDENTIALS_FILE)) {
        Ok(text) => {
            let f: File = serde_json::from_str(&text).map_err(|e| other(format!("{CREDENTIALS_FILE}: {e}")))?;
            let i = f
                .installed
                .ok_or_else(|| other(format!("{CREDENTIALS_FILE} is not a \"Desktop app\" OAuth client")))?;
            Ok(Client { id: i.client_id, secret: i.client_secret })
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => match option_env!("GMEET_OAUTH_CLIENT_ID") {
            Some(id) if !id.is_empty() => Ok(Client {
                id: id.into(),
                secret: option_env!("GMEET_OAUTH_CLIENT_SECRET").unwrap_or_default().into(),
            }),
            _ => Err(Error::NoCredentials),
        },
        Err(e) => Err(other(e)),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Token {
    pub access_token: String,
    pub refresh_token: String,
    /// Unix time when the access token expires.
    pub expires_at: i64,
}

impl Token {
    fn expired(&self) -> bool {
        chrono::Utc::now().timestamp() >= self.expires_at - 60
    }
}

#[derive(Deserialize)]
struct TokenReply {
    access_token: String,
    #[serde(default)]
    refresh_token: String,
    #[serde(default)]
    expires_in: i64,
}

fn random_b64(n: usize) -> Result<String, Error> {
    let mut buf = vec![0u8; n];
    getrandom::fill(&mut buf).map_err(other)?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

/// PKCE S256 challenge for `verifier`.
fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                match std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                    Some(v) => {
                        out.push(v);
                        i += 2;
                    }
                    None => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Reads one query parameter from the request target (`/callback?a=b&c=d`).
fn query_param(target: &str, name: &str) -> Option<String> {
    let query = target.split_once('?')?.1;
    query.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        (k == name).then(|| decode(v))
    })
}

/// Outcome of a request to the loopback server.
#[derive(Debug, PartialEq)]
enum Callback {
    Code(String),
    Failed(String),
    /// Not the callback (a favicon request, for example).
    Ignore,
}

fn parse_callback(target: &str, state: &str) -> Callback {
    if !target.starts_with("/callback") {
        return Callback::Ignore;
    }
    if query_param(target, "state").as_deref() != Some(state) {
        return Callback::Failed("state mismatch in callback".into());
    }
    if let Some(e) = query_param(target, "error") {
        return Callback::Failed(format!("authorization denied: {e}"));
    }
    match query_param(target, "code") {
        Some(c) if !c.is_empty() => Callback::Code(c),
        _ => Callback::Failed("callback without code".into()),
    }
}

fn respond(mut stream: TcpStream, status: &str, body: &str) {
    let html = format!(
        "<!doctype html><meta charset=utf-8><title>gmeet</title><p style=\"font-family:sans-serif\">{body}</p>"
    );
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
        html.len()
    );
}

/// Runs the authorization flow: starts a server on a random loopback port,
/// calls `open` with the consent URL and waits for Google to redirect the
/// browser back. Set `cancel` to give up.
pub fn login(client: &Client, cancel: &AtomicBool, open: impl Fn(&str)) -> Result<Token, Error> {
    let listener = TcpListener::bind("127.0.0.1:0").map_err(other)?;
    listener.set_nonblocking(true).map_err(other)?;
    let port = listener.local_addr().map_err(other)?.port();
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let state = random_b64(24)?;
    let verifier = random_b64(48)?;

    let url = format!(
        "{AUTH_URL}?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&code_challenge={}&code_challenge_method=S256&access_type=offline&prompt=consent",
        encode(&client.id),
        encode(&redirect),
        encode(SCOPES),
        encode(&state),
        challenge(&verifier),
    );
    open(&url);

    let deadline = Instant::now() + Duration::from_secs(5 * 60);
    let code = loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        if Instant::now() > deadline {
            return Err(other("sign-in timed out"));
        }
        let stream = match listener.accept() {
            Ok((s, _)) => s,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(200));
                continue;
            }
            Err(e) => return Err(other(e)),
        };
        let _ = stream.set_nonblocking(false);
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        let mut line = String::new();
        if BufReader::new(&stream).read_line(&mut line).is_err() {
            continue;
        }
        let target = line.split_whitespace().nth(1).unwrap_or("");
        match parse_callback(target, &state) {
            Callback::Code(c) => {
                respond(
                    stream,
                    "200 OK",
                    "gmeet: signed in. You can close this tab. / Login concluído. Pode fechar esta aba.",
                );
                break c;
            }
            Callback::Failed(e) => {
                respond(stream, "400 Bad Request", "gmeet: sign-in failed. / Falha no login.");
                return Err(other(e));
            }
            Callback::Ignore => respond(stream, "404 Not Found", ""),
        }
    };

    token_request(&[
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("client_id", &client.id),
        ("client_secret", &client.secret),
        ("redirect_uri", &redirect),
        ("code_verifier", &verifier),
    ])
}

fn token_request(form: &[(&str, &str)]) -> Result<Token, Error> {
    let resp = ureq::post(TOKEN_URL).timeout(Duration::from_secs(30)).send_form(form);
    match resp {
        Ok(r) => {
            let t: TokenReply = r.into_json().map_err(other)?;
            Ok(Token {
                access_token: t.access_token,
                refresh_token: t.refresh_token,
                expires_at: chrono::Utc::now().timestamp() + t.expires_in.max(60),
            })
        }
        Err(ureq::Error::Status(_, r)) => {
            let body = r.into_string().unwrap_or_default();
            if body.contains("invalid_grant") {
                Err(Error::Revoked)
            } else {
                Err(other(format!("token endpoint: {body}")))
            }
        }
        Err(e) => Err(other(e)),
    }
}

/// Returns a valid access token, refreshing it when it expired.
/// `changed` is true when `token` was updated and must be saved.
pub fn fresh(client: &Client, token: &mut Token) -> Result<bool, Error> {
    if !token.expired() {
        return Ok(false);
    }
    if token.refresh_token.is_empty() {
        return Err(Error::Revoked);
    }
    let new = token_request(&[
        ("grant_type", "refresh_token"),
        ("refresh_token", &token.refresh_token),
        ("client_id", &client.id),
        ("client_secret", &client.secret),
    ])?;
    token.access_token = new.access_token;
    token.expires_at = new.expires_at;
    if !new.refresh_token.is_empty() {
        token.refresh_token = new.refresh_token;
    }
    Ok(true)
}

/// Forces the next `fresh` call to refresh the access token.
pub fn expire(token: &mut Token) {
    token.expires_at = 0;
}

/// Address of the account the token belongs to.
pub fn email(token: &Token) -> Result<String, Error> {
    #[derive(Deserialize)]
    struct Info {
        #[serde(default)]
        email: String,
    }
    let info: Info = ureq::get(USERINFO_URL)
        .timeout(Duration::from_secs(30))
        .set("Authorization", &format!("Bearer {}", token.access_token))
        .call()
        .map_err(other)?
        .into_json()
        .map_err(other)?;
    if info.email.is_empty() { Err(other("userinfo has no email")) } else { Ok(info.email) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("gmeet-auth-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn client_from_file() {
        let d = temp_dir("ok");
        std::fs::write(d.join(CREDENTIALS_FILE), r#"{"installed":{"client_id":"id-1","client_secret":"secret-1"}}"#)
            .unwrap();
        assert_eq!(load_client(&d).unwrap(), Client { id: "id-1".into(), secret: "secret-1".into() });
        std::fs::write(d.join(CREDENTIALS_FILE), r#"{"web":{"client_id":"id-1"}}"#).unwrap();
        assert!(load_client(&d).is_err());
        std::fs::remove_file(d.join(CREDENTIALS_FILE)).unwrap();
        if option_env!("GMEET_OAUTH_CLIENT_ID").is_none_or(str::is_empty) {
            assert!(matches!(load_client(&d), Err(Error::NoCredentials)));
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn pkce_challenge_matches_rfc_7636() {
        assert_eq!(
            challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn callback_parsing() {
        assert_eq!(parse_callback("/callback?state=s1&code=4%2Fabc", "s1"), Callback::Code("4/abc".into()));
        assert!(matches!(parse_callback("/callback?state=other&code=x", "s1"), Callback::Failed(_)));
        assert!(matches!(parse_callback("/callback?state=s1&error=access_denied", "s1"), Callback::Failed(_)));
        assert!(matches!(parse_callback("/callback?state=s1", "s1"), Callback::Failed(_)));
        assert_eq!(parse_callback("/favicon.ico", "s1"), Callback::Ignore);
    }

    #[test]
    fn percent_decoding() {
        assert_eq!(decode("a%20b+c%2F"), "a b c/");
        assert_eq!(decode("100%"), "100%");
    }
}
