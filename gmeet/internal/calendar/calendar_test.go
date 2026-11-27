package calendar

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"
)

const pageOne = `{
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
}`

const pageTwo = `{
  "items": [
    {"id": "pasted", "summary": "Client call", "description": "Join: https://meet.google.com/xyz-abcd-efg now",
     "start": {"dateTime": "2026-11-12T17:00:00-03:00"}, "end": {"dateTime": "2026-11-12T18:00:00-03:00"}},
    {"id": "entrypoint", "summary": "Review",
     "conferenceData": {"entryPoints": [
       {"entryPointType": "phone", "uri": "tel:+1-555"},
       {"entryPointType": "video", "uri": "https://meet.google.com/ggg-hhhh-iii"}]},
     "start": {"dateTime": "2026-11-12T19:00:00-03:00"}, "end": {"dateTime": "2026-11-12T20:00:00-03:00"}}
  ]
}`

func TestUpcoming(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path != "/calendars/primary/events" {
			http.NotFound(w, r)
			return
		}
		if r.URL.Query().Get("singleEvents") != "true" {
			http.Error(w, "singleEvents missing", http.StatusBadRequest)
			return
		}
		if r.URL.Query().Get("pageToken") == "p2" {
			_, _ = w.Write([]byte(pageTwo))
			return
		}
		_, _ = w.Write([]byte(pageOne))
	}))
	defer srv.Close()

	c := &Client{HTTP: srv.Client(), BaseURL: srv.URL}
	now := time.Now()
	events, err := c.Upcoming(context.Background(), now, now.Add(24*time.Hour))
	if err != nil {
		t.Fatal(err)
	}

	want := map[string]string{
		"meet":       "https://meet.google.com/aaa-bbbb-ccc",
		"pasted":     "https://meet.google.com/xyz-abcd-efg",
		"entrypoint": "https://meet.google.com/ggg-hhhh-iii",
	}
	if len(events) != len(want) {
		t.Fatalf("got %d events, want %d: %+v", len(events), len(want), events)
	}
	for _, e := range events {
		if want[e.ID] != e.MeetURL {
			t.Errorf("event %q: MeetURL = %q, want %q", e.ID, e.MeetURL, want[e.ID])
		}
	}
	if got := events[0].End.Sub(events[0].Start); got != 30*time.Minute {
		t.Errorf("first event lasts %v, want 30m", got)
	}
}

func TestUpcomingUnauthorized(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		w.WriteHeader(http.StatusUnauthorized)
	}))
	defer srv.Close()

	c := &Client{HTTP: srv.Client(), BaseURL: srv.URL}
	_, err := c.Upcoming(context.Background(), time.Now(), time.Now().Add(time.Hour))
	if !errors.Is(err, ErrUnauthorized) {
		t.Errorf("err = %v, want ErrUnauthorized", err)
	}
}
