// Package calendar reads upcoming meetings from the Google Calendar API.
package calendar

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"net/url"
	"regexp"
	"time"
)

const defaultBaseURL = "https://www.googleapis.com/calendar/v3"

// ErrUnauthorized means Google rejected the token. The user has to sign in again.
var ErrUnauthorized = errors.New("calendar: unauthorized")

// Event is a calendar event that has a Google Meet link.
type Event struct {
	ID      string
	Title   string
	MeetURL string
	Start   time.Time
	End     time.Time
}

// Client fetches events from the signed-in user's primary calendar.
type Client struct {
	// HTTP must add the OAuth token to requests.
	HTTP *http.Client
	// BaseURL overrides the API address. Empty means the Google API.
	BaseURL string
}

type apiEvent struct {
	ID          string `json:"id"`
	Status      string `json:"status"`
	Summary     string `json:"summary"`
	Location    string `json:"location"`
	Description string `json:"description"`
	HangoutLink string `json:"hangoutLink"`
	Start       struct {
		DateTime string `json:"dateTime"`
	} `json:"start"`
	End struct {
		DateTime string `json:"dateTime"`
	} `json:"end"`
	ConferenceData struct {
		EntryPoints []struct {
			Type string `json:"entryPointType"`
			URI  string `json:"uri"`
		} `json:"entryPoints"`
	} `json:"conferenceData"`
	Attendees []struct {
		Self           bool   `json:"self"`
		ResponseStatus string `json:"responseStatus"`
	} `json:"attendees"`
}

type apiPage struct {
	Items         []apiEvent `json:"items"`
	NextPageToken string     `json:"nextPageToken"`
}

// Upcoming returns the events with a Meet link that end after from and start
// before to, ordered by start time. Cancelled events, all-day events and
// invitations the user declined are left out.
func (c *Client) Upcoming(ctx context.Context, from, to time.Time) ([]Event, error) {
	base := c.BaseURL
	if base == "" {
		base = defaultBaseURL
	}

	q := url.Values{
		"timeMin":      {from.Format(time.RFC3339)},
		"timeMax":      {to.Format(time.RFC3339)},
		"singleEvents": {"true"},
		"orderBy":      {"startTime"},
		"maxResults":   {"100"},
	}

	var events []Event
	for {
		page, err := c.fetch(ctx, base+"/calendars/primary/events?"+q.Encode())
		if err != nil {
			return nil, err
		}
		for _, item := range page.Items {
			if ev, ok := item.toEvent(); ok {
				events = append(events, ev)
			}
		}
		if page.NextPageToken == "" {
			return events, nil
		}
		q.Set("pageToken", page.NextPageToken)
	}
}

func (c *Client) fetch(ctx context.Context, endpoint string) (*apiPage, error) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, endpoint, nil)
	if err != nil {
		return nil, err
	}
	resp, err := c.HTTP.Do(req)
	if err != nil {
		return nil, err
	}
	defer func() { _ = resp.Body.Close() }()

	switch {
	case resp.StatusCode == http.StatusUnauthorized:
		return nil, ErrUnauthorized
	case resp.StatusCode != http.StatusOK:
		return nil, fmt.Errorf("calendar: API returned %s", resp.Status)
	}

	var page apiPage
	if err := json.NewDecoder(resp.Body).Decode(&page); err != nil {
		return nil, fmt.Errorf("calendar: decode response: %w", err)
	}
	return &page, nil
}

func (e apiEvent) toEvent() (Event, bool) {
	if e.Status == "cancelled" || e.Start.DateTime == "" {
		return Event{}, false
	}
	for _, a := range e.Attendees {
		if a.Self && a.ResponseStatus == "declined" {
			return Event{}, false
		}
	}
	link := e.meetURL()
	if link == "" {
		return Event{}, false
	}
	start, err := time.Parse(time.RFC3339, e.Start.DateTime)
	if err != nil {
		return Event{}, false
	}
	end, err := time.Parse(time.RFC3339, e.End.DateTime)
	if err != nil {
		end = start.Add(time.Hour)
	}
	return Event{ID: e.ID, Title: e.Summary, MeetURL: link, Start: start, End: end}, true
}

var meetLink = regexp.MustCompile(`https://meet\.google\.com/[a-z0-9-]+`)

// meetURL finds the Meet link. Events created in Calendar carry it in
// hangoutLink; links pasted by hand end up in the location or description.
func (e apiEvent) meetURL() string {
	if e.HangoutLink != "" {
		return e.HangoutLink
	}
	for _, ep := range e.ConferenceData.EntryPoints {
		if ep.Type == "video" && meetLink.MatchString(ep.URI) {
			return ep.URI
		}
	}
	if m := meetLink.FindString(e.Location); m != "" {
		return m
	}
	return meetLink.FindString(e.Description)
}
