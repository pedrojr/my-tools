package scheduler

import (
	"testing"
	"time"

	"github.com/pedrojr/gmeet/internal/calendar"
)

var start = time.Date(2026, 11, 12, 14, 0, 0, 0, time.UTC)

func event(id string, start time.Time) calendar.Event {
	return calendar.Event{ID: id, Start: start, End: start.Add(30 * time.Minute)}
}

func TestDueWindow(t *testing.T) {
	tests := []struct {
		name   string
		offset time.Duration // relative to the meeting start
		want   bool
	}{
		{"before lead time", -6 * time.Minute, false},
		{"exactly at lead time", -5 * time.Minute, true},
		{"between lead and start", -2 * time.Minute, true},
		{"just started", time.Minute, true},
		{"after grace", 10 * time.Minute, false},
		{"after end", 40 * time.Minute, false},
	}
	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			s := New(5 * time.Minute)
			due := s.Due([]calendar.Event{event("a", start)}, start.Add(tt.offset))
			if got := len(due) == 1; got != tt.want {
				t.Errorf("due = %v, want %v", got, tt.want)
			}
		})
	}
}

func TestDueReturnsEachMeetingOnce(t *testing.T) {
	s := New(5 * time.Minute)
	events := []calendar.Event{event("a", start)}

	if got := len(s.Due(events, start.Add(-4*time.Minute))); got != 1 {
		t.Fatalf("first call returned %d events, want 1", got)
	}
	if got := len(s.Due(events, start.Add(-3*time.Minute))); got != 0 {
		t.Errorf("second call returned %d events, want 0", got)
	}
}

func TestDueOpensRescheduledMeetingAgain(t *testing.T) {
	s := New(5 * time.Minute)
	s.Due([]calendar.Event{event("a", start)}, start.Add(-4*time.Minute))

	later := start.Add(time.Hour)
	if got := len(s.Due([]calendar.Event{event("a", later)}, later.Add(-time.Minute))); got != 1 {
		t.Errorf("rescheduled meeting returned %d events, want 1", got)
	}
}

func TestMarkOpenedSkipsMeeting(t *testing.T) {
	s := New(5 * time.Minute)
	e := event("a", start)
	s.MarkOpened(e)
	if got := len(s.Due([]calendar.Event{e}, start.Add(-time.Minute))); got != 0 {
		t.Errorf("returned %d events, want 0", got)
	}
}

func TestNext(t *testing.T) {
	events := []calendar.Event{event("a", start), event("b", start.Add(time.Hour))}

	if e, ok := Next(events, start.Add(10*time.Minute)); !ok || e.ID != "a" {
		t.Errorf("during a: got %q, %v", e.ID, ok)
	}
	if e, ok := Next(events, start.Add(45*time.Minute)); !ok || e.ID != "b" {
		t.Errorf("after a: got %q, %v", e.ID, ok)
	}
	if _, ok := Next(events, start.Add(3*time.Hour)); ok {
		t.Error("after all events: expected none")
	}
}
