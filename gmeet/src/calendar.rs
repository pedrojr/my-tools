//! Reads upcoming meetings from the Google Calendar API.

use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;

const BASE_URL: &str = "https://www.googleapis.com/calendar/v3";

/// A calendar event that has a Google Meet link.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub id: String,
    pub title: String,
    pub meet_url: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

#[derive(Debug)]
pub enum Error {
    /// Google rejected the token: the user has to sign in again.
    Unauthorized,
    Other(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Unauthorized => f.write_str("calendar: unauthorized"),
            Error::Other(e) => f.write_str(e),
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct When {
    #[serde(rename = "dateTime")]
    date_time: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct EntryPoint {
    #[serde(rename = "entryPointType")]
    kind: String,
    uri: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Conference {
    #[serde(rename = "entryPoints")]
    entry_points: Vec<EntryPoint>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Attendee {
    #[serde(rename = "self")]
    is_self: bool,
    #[serde(rename = "responseStatus")]
    response: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ApiEvent {
    id: String,
    status: String,
    summary: String,
    location: String,
    description: String,
    #[serde(rename = "hangoutLink")]
    hangout_link: String,
    start: When,
    end: When,
    #[serde(rename = "conferenceData")]
    conference: Conference,
    attendees: Vec<Attendee>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Page {
    items: Vec<ApiEvent>,
    #[serde(rename = "nextPageToken")]
    next_page_token: String,
}

/// First `https://meet.google.com/<code>` link in `s`.
fn find_meet(s: &str) -> Option<String> {
    const PREFIX: &str = "https://meet.google.com/";
    let mut rest = s;
    while let Some(i) = rest.find(PREFIX) {
        let after = &rest[i + PREFIX.len()..];
        let code: String =
            after.chars().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-').collect();
        if !code.is_empty() {
            return Some(format!("{PREFIX}{code}"));
        }
        rest = after;
    }
    None
}

impl ApiEvent {
    /// Events created in Calendar carry the link in hangoutLink; links pasted
    /// by hand end up in the location or the description.
    fn meet_url(&self) -> Option<String> {
        if !self.hangout_link.is_empty() {
            return Some(self.hangout_link.clone());
        }
        self.conference
            .entry_points
            .iter()
            .find(|ep| ep.kind == "video" && find_meet(&ep.uri).is_some())
            .map(|ep| ep.uri.clone())
            .or_else(|| find_meet(&self.location))
            .or_else(|| find_meet(&self.description))
    }

    /// Cancelled events, all-day events and declined invitations are left out.
    fn into_event(self) -> Option<Event> {
        if self.status == "cancelled" || self.start.date_time.is_empty() {
            return None;
        }
        if self.attendees.iter().any(|a| a.is_self && a.response == "declined") {
            return None;
        }
        let meet_url = self.meet_url()?;
        let start = DateTime::parse_from_rfc3339(&self.start.date_time).ok()?.with_timezone(&Utc);
        let end = DateTime::parse_from_rfc3339(&self.end.date_time)
            .map(|t| t.with_timezone(&Utc))
            .unwrap_or(start + Duration::hours(1));
        Some(Event { id: self.id, title: self.summary, meet_url, start, end })
    }
}

/// Parses one page of `events.list`; returns its events and the next page token.
fn parse_page(json: &str) -> Result<(Vec<Event>, Option<String>), Error> {
    let page: Page = serde_json::from_str(json).map_err(|e| Error::Other(format!("calendar: decode response: {e}")))?;
    let next = (!page.next_page_token.is_empty()).then_some(page.next_page_token);
    Ok((page.items.into_iter().filter_map(ApiEvent::into_event).collect(), next))
}

/// Events with a Meet link that end after `from` and start before `to`,
/// ordered by start time, from the user's primary calendar.
pub fn upcoming(token: &str, from: DateTime<Utc>, to: DateTime<Utc>) -> Result<Vec<Event>, Error> {
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(30)).build();
    let mut events = Vec::new();
    let mut page_token: Option<String> = None;
    loop {
        let mut req = agent
            .get(&format!("{BASE_URL}/calendars/primary/events"))
            .set("Authorization", &format!("Bearer {token}"))
            .query("timeMin", &from.to_rfc3339())
            .query("timeMax", &to.to_rfc3339())
            .query("singleEvents", "true")
            .query("orderBy", "startTime")
            .query("maxResults", "100");
        if let Some(p) = &page_token {
            req = req.query("pageToken", p);
        }
        let body = match req.call() {
            Ok(r) => r.into_string().map_err(|e| Error::Other(e.to_string()))?,
            Err(ureq::Error::Status(401, _)) => return Err(Error::Unauthorized),
            Err(ureq::Error::Status(code, _)) => return Err(Error::Other(format!("calendar: API returned {code}"))),
            Err(e) => return Err(Error::Other(e.to_string())),
        };
        let (mut page, next) = parse_page(&body)?;
        events.append(&mut page);
        match next {
            Some(n) => page_token = Some(n),
            None => return Ok(events),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE_ONE: &str = r#"{
      "nextPageToken": "p2",
      "items": [
        {"id": "meet", "summary": "Daily", "hangoutLink": "https://meet.google.com/aaa-bbbb-ccc",
         "start": {"dateTime": "2026-11-12T14:00:00-03:00"}, "end": {"dateTime": "2026-11-12T14:30:00-03:00"}},
        {"id": "allday", "summary": "Holiday", "hangoutLink": "https://meet.google.com/aaa-bbbb-ccc",
         "start": {"date": "2026-11-12"}, "end": {"date": "2026-11-13"}},
        {"id": "nolink", "summary": "Lunch",
         "start": {"dateTime": "2026-11-12T12:00:00-03:00"}, "end": {"dateTime": "2026-11-12T13:00:00-03:00"}},
        {"id": "declined", "summary": "Skipped", "hangoutLink": "https://meet.google.com/ddd-eeee-fff",
         "start": {"dateTime": "2026-11-12T15:00:00-03:00"}, "end": {"dateTime": "2026-11-12T16:00:00-03:00"},
         "attendees": [{"self": true, "responseStatus": "declined"}]},
        {"id": "cancelled", "status": "cancelled", "hangoutLink": "https://meet.google.com/ddd-eeee-fff",
         "start": {"dateTime": "2026-11-12T15:00:00-03:00"}, "end": {"dateTime": "2026-11-12T16:00:00-03:00"}}
      ]
    }"#;

    const PAGE_TWO: &str = r#"{
      "items": [
        {"id": "pasted", "summary": "Client call", "description": "Join: https://meet.google.com/xyz-abcd-efg now",
         "start": {"dateTime": "2026-11-12T17:00:00-03:00"}, "end": {"dateTime": "2026-11-12T18:00:00-03:00"}},
        {"id": "entrypoint", "summary": "Review",
         "conferenceData": {"entryPoints": [
           {"entryPointType": "phone", "uri": "tel:+1-555"},
           {"entryPointType": "video", "uri": "https://meet.google.com/ggg-hhhh-iii"}]},
         "start": {"dateTime": "2026-11-12T19:00:00-03:00"}, "end": {"dateTime": "2026-11-12T20:00:00-03:00"}}
      ]
    }"#;

    #[test]
    fn filters_and_finds_links() {
        let (one, next) = parse_page(PAGE_ONE).unwrap();
        assert_eq!(next.as_deref(), Some("p2"));
        let (two, next) = parse_page(PAGE_TWO).unwrap();
        assert_eq!(next, None);
        let all: Vec<_> = one.into_iter().chain(two).collect();
        let got: Vec<_> = all.iter().map(|e| (e.id.as_str(), e.meet_url.as_str())).collect();
        assert_eq!(
            got,
            [
                ("meet", "https://meet.google.com/aaa-bbbb-ccc"),
                ("pasted", "https://meet.google.com/xyz-abcd-efg"),
                ("entrypoint", "https://meet.google.com/ggg-hhhh-iii"),
            ]
        );
        assert_eq!(all[0].end - all[0].start, Duration::minutes(30));
    }

    #[test]
    fn meet_link_in_text() {
        assert_eq!(
            find_meet("see https://meet.google.com/abc-defg-hij."),
            Some("https://meet.google.com/abc-defg-hij".into())
        );
        assert_eq!(find_meet("https://meet.google.com/ then nothing"), None);
        assert_eq!(find_meet("no link"), None);
    }
}
