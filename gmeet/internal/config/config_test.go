package config

import (
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestLoadMissingFileReturnsDefaults(t *testing.T) {
	cfg, err := Load(t.TempDir())
	if err != nil {
		t.Fatal(err)
	}
	if cfg.Lead() != 5*time.Minute {
		t.Errorf("Lead() = %v, want 5m", cfg.Lead())
	}
}

func TestSaveThenLoad(t *testing.T) {
	dir := t.TempDir()
	want := Config{LeadMinutes: 3, Paused: true, Email: "a@example.com"}
	if err := Save(dir, want); err != nil {
		t.Fatal(err)
	}
	got, err := Load(dir)
	if err != nil {
		t.Fatal(err)
	}
	if got != want {
		t.Errorf("Load() = %+v, want %+v", got, want)
	}
}

func TestLoadRejectsInvalidLead(t *testing.T) {
	dir := t.TempDir()
	if err := os.WriteFile(filepath.Join(dir, fileName), []byte(`{"lead_minutes":-2}`), 0o600); err != nil {
		t.Fatal(err)
	}
	cfg, err := Load(dir)
	if err != nil {
		t.Fatal(err)
	}
	if cfg.LeadMinutes != defaultLeadMins {
		t.Errorf("LeadMinutes = %d, want %d", cfg.LeadMinutes, defaultLeadMins)
	}
}
