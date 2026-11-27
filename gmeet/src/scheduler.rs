//! Decides when a meeting link has to be opened.

use std::collections::HashMap;

use chrono::{DateTime, Duration, Utc};

use crate::calendar::Event;

/// Remembers which meetings were already opened.
pub struct Scheduler {
    /// How long before the start a meeting becomes due.
    pub lead: Duration,
    /// How long after the start a meeting can still be opened. It covers the
    /// computer waking up or gmeet starting a little late.
    pub grace: Duration,
    opened: HashMap<String, DateTime<Utc>>,
}

/// The key includes the start time, so a rescheduled meeting is opened again.
fn key(e: &Event) -> String {
    format!("{}@{}", e.id, e.start.timestamp())
}

impl Scheduler {
    pub fn new(lead: Duration) -> Self {
        Self { lead, grace: Duration::minutes(10), opened: HashMap::new() }
    }

    /// Events that should be opened at `now`. Each meeting is returned once.
    pub fn due(&mut self, events: &[Event], now: DateTime<Utc>) -> Vec<Event> {
        // Forget meetings that ended more than a day ago.
        self.opened.retain(|_, end| now - *end <= Duration::hours(24));
        let mut due = Vec::new();
        for e in events {
            if now < e.start - self.lead || now >= e.start + self.grace || now >= e.end {
                continue;
            }
            if self.opened.contains_key(&key(e)) {
                continue;
            }
            self.mark_opened(e);
            due.push(e.clone());
        }
        due
    }

    /// Records that `e` was opened, for example by hand from the menu.
    pub fn mark_opened(&mut self, e: &Event) {
        self.opened.insert(key(e), e.end);
    }
}

/// First event that has not ended at `now`.
pub fn next(events: &[Event], now: DateTime<Utc>) -> Option<&Event> {
    events.iter().find(|e| now < e.end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn start() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 12, 14, 0, 0).unwrap()
    }

    fn event(id: &str, start: DateTime<Utc>) -> Event {
        Event {
            id: id.into(),
            title: String::new(),
            meet_url: String::new(),
            start,
            end: start + Duration::minutes(30),
        }
    }

    #[test]
    fn due_window() {
        for (offset, want) in [(-6, false), (-5, true), (-2, true), (1, true), (10, false), (40, false)] {
            let mut s = Scheduler::new(Duration::minutes(5));
            let due = s.due(&[event("a", start())], start() + Duration::minutes(offset));
            assert_eq!(due.len() == 1, want, "offset {offset} min");
        }
    }

    #[test]
    fn each_meeting_once() {
        let mut s = Scheduler::new(Duration::minutes(5));
        let events = [event("a", start())];
        assert_eq!(s.due(&events, start() - Duration::minutes(4)).len(), 1);
        assert_eq!(s.due(&events, start() - Duration::minutes(3)).len(), 0);
    }

    #[test]
    fn rescheduled_meeting_opens_again() {
        let mut s = Scheduler::new(Duration::minutes(5));
        s.due(&[event("a", start())], start() - Duration::minutes(4));
        let later = start() + Duration::hours(1);
        assert_eq!(s.due(&[event("a", later)], later - Duration::minutes(1)).len(), 1);
    }

    #[test]
    fn mark_opened_skips() {
        let mut s = Scheduler::new(Duration::minutes(5));
        let e = event("a", start());
        s.mark_opened(&e);
        assert!(s.due(&[e], start() - Duration::minutes(1)).is_empty());
    }

    #[test]
    fn next_event() {
        let events = [event("a", start()), event("b", start() + Duration::hours(1))];
        assert_eq!(next(&events, start() + Duration::minutes(10)).unwrap().id, "a");
        assert_eq!(next(&events, start() + Duration::minutes(45)).unwrap().id, "b");
        assert!(next(&events, start() + Duration::hours(3)).is_none());
    }
}
