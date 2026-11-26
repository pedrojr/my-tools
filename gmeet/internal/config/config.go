// Package config loads and saves the user's settings.
package config

import (
	"encoding/json"
	"errors"
	"io/fs"
	"os"
	"path/filepath"
	"time"
)

const (
	appDir          = "gmeet"
	fileName        = "config.json"
	defaultLeadMins = 5
)

// Config holds the settings persisted between runs.
type Config struct {
	// LeadMinutes is how long before the start of a meeting its link is opened.
	LeadMinutes int `json:"lead_minutes"`
	// Paused disables automatic opening while keeping the calendar in sync.
	Paused bool `json:"paused"`
	// Email is the Google account that signed in. It is filled in by gmeet.
	Email string `json:"email,omitempty"`
	// ChromePath overrides Chrome auto-detection.
	ChromePath string `json:"chrome_path,omitempty"`
}

// Lead returns LeadMinutes as a duration.
func (c Config) Lead() time.Duration {
	return time.Duration(c.LeadMinutes) * time.Minute
}

// Dir returns the directory where gmeet keeps its files, creating it if needed.
func Dir() (string, error) {
	base, err := os.UserConfigDir()
	if err != nil {
		return "", err
	}
	dir := filepath.Join(base, appDir)
	if err := os.MkdirAll(dir, 0o700); err != nil {
		return "", err
	}
	return dir, nil
}

// Load reads the config stored in dir. A missing file yields the defaults.
func Load(dir string) (Config, error) {
	cfg := Config{LeadMinutes: defaultLeadMins}
	data, err := os.ReadFile(filepath.Join(dir, fileName))
	if errors.Is(err, fs.ErrNotExist) {
		return cfg, nil
	}
	if err != nil {
		return cfg, err
	}
	if err := json.Unmarshal(data, &cfg); err != nil {
		return Config{LeadMinutes: defaultLeadMins}, err
	}
	if cfg.LeadMinutes <= 0 {
		cfg.LeadMinutes = defaultLeadMins
	}
	return cfg, nil
}

// Save writes cfg to dir. It writes to a temporary file first so a crash
// cannot leave a truncated config behind.
func Save(dir string, cfg Config) error {
	data, err := json.MarshalIndent(cfg, "", "  ")
	if err != nil {
		return err
	}
	path := filepath.Join(dir, fileName)
	tmp := path + ".tmp"
	if err := os.WriteFile(tmp, append(data, '\n'), 0o600); err != nil {
		return err
	}
	return os.Rename(tmp, path)
}
