// Package scheduler decides when a meeting link has to be opened.
package scheduler

import (
	"strconv"
	"time"

	"github.com/pedrojr/gmeet/internal/calendar"
)

// Scheduler remembers which meetings were already opened. It is not safe for
// concurrent use.
type Scheduler struct {
	// Lead is how long before the start a meeting becomes due.
	Lead time.Duration
	// Grace is how long after the start a meeting can still be opened. It
	// covers the computer waking up or gmeet starting a little late.
	Grace time.Duration

	opened map[string]time.Time
}

// New returns a scheduler with the given lead time and a 10 minute grace.
func New(lead time.Duration) *Scheduler {
	return &Scheduler{Lead: lead, Grace: 10 * time.Minute, opened: map[string]time.Time{}}
}

// Due returns the events that should be opened at now and marks them as
// opened, so each meeting is returned once.
func (s *Scheduler) Due(events []calendar.Event, now time.Time) []calendar.Event {
	s.prune(now)

	var due []calendar.Event
	for _, e := range events {
		if now.Before(e.Start.Add(-s.Lead)) || !now.Before(e.Start.Add(s.Grace)) || !now.Before(e.End) {
			continue
		}
		if _, done := s.opened[key(e)]; done {
			continue
		}
		s.MarkOpened(e)
		due = append(due, e)
	}
	return due
}

// MarkOpened records that e was opened, for example by hand from the menu.
func (s *Scheduler) MarkOpened(e calendar.Event) {
	s.opened[key(e)] = e.End
}

// Next returns the first event that has not ended at now.
func Next(events []calendar.Event, now time.Time) (calendar.Event, bool) {
	for _, e := range events {
		if now.Before(e.End) {
			return e, true
		}
	}
	return calendar.Event{}, false
}

// prune forgets meetings that ended more than a day ago.
func (s *Scheduler) prune(now time.Time) {
	for k, end := range s.opened {
		if now.Sub(end) > 24*time.Hour {
			delete(s.opened, k)
		}
	}
}

// key includes the start time so a rescheduled meeting is opened again.
func key(e calendar.Event) string {
	return e.ID + "@" + strconv.FormatInt(e.Start.Unix(), 10)
}
