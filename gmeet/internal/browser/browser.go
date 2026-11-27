// Package browser opens meeting links in Google Chrome, in the profile where
// the calendar account is signed in.
//
// It never reads cookies. It reads the list of profiles Chrome keeps in its
// "Local State" file, picks the one that belongs to the account and starts
// Chrome with --profile-directory, so the page loads with that profile's
// existing session.
package browser

import (
	"context"
	"encoding/json"
	"errors"
	"net/url"
	"os"
	"os/exec"
	"path/filepath"
	"sort"
	"strings"
)

// ErrNotFound means no Chrome installation was found.
var ErrNotFound = errors.New("browser: Chrome not found")

// Install is a Chrome (or Chromium) installation.
type Install struct {
	// Binary is the path of the executable.
	Binary string
	// UserDataDir is where the installation keeps its profiles.
	UserDataDir string
}

// Find locates Chrome. A non-empty override is used as the executable path.
func Find(override string) (Install, error) {
	found := candidates()

	if override != "" {
		inst := Install{Binary: override}
		if len(found) > 0 {
			inst.UserDataDir = found[0].UserDataDir
		}
		return inst, nil
	}
	for _, c := range found {
		if info, err := os.Stat(c.Binary); err == nil && !info.IsDir() {
			return c, nil
		}
	}
	return Install{}, ErrNotFound
}

// ProfileFor returns the directory name of the Chrome profile signed in as
// email, such as "Default" or "Profile 2". ok is false when no profile matches.
func ProfileFor(userDataDir, email string) (profile string, ok bool) {
	if userDataDir == "" || email == "" {
		return "", false
	}
	data, err := os.ReadFile(filepath.Join(userDataDir, "Local State"))
	if err != nil {
		return "", false
	}
	var state struct {
		Profile struct {
			InfoCache map[string]struct {
				UserName string `json:"user_name"`
			} `json:"info_cache"`
		} `json:"profile"`
	}
	if err := json.Unmarshal(data, &state); err != nil {
		return "", false
	}

	var matches []string
	for dir, info := range state.Profile.InfoCache {
		if strings.EqualFold(info.UserName, email) {
			matches = append(matches, dir)
		}
	}
	if len(matches) == 0 {
		return "", false
	}
	sort.Strings(matches)
	return matches[0], true
}

// MeetURL adds the authuser parameter to a Meet link. It tells Google which
// signed-in account to use when the profile has more than one.
func MeetURL(raw, email string) string {
	if email == "" {
		return raw
	}
	u, err := url.Parse(raw)
	if err != nil {
		return raw
	}
	q := u.Query()
	q.Set("authuser", email)
	u.RawQuery = q.Encode()
	return u.String()
}

// Open starts Chrome on link. An empty profile lets Chrome use the last
// active one.
func Open(inst Install, profile, link string) error {
	var args []string
	if profile != "" {
		args = append(args, "--profile-directory="+profile)
	}
	args = append(args, link)

	// Chrome must outlive gmeet, so the command is not tied to a cancellable context.
	cmd := exec.CommandContext(context.Background(), inst.Binary, args...)
	if err := cmd.Start(); err != nil {
		return err
	}
	go func() { _ = cmd.Wait() }()
	return nil
}
