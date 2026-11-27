package browser

import (
	"os"
	"path/filepath"
	"testing"
)

const localState = `{
  "profile": {
    "info_cache": {
      "Default":   {"name": "Personal", "user_name": "me@gmail.com"},
      "Profile 1": {"name": "Work",     "user_name": "Me@Company.com"},
      "Profile 2": {"name": "Guest",    "user_name": ""}
    }
  }
}`

func TestProfileFor(t *testing.T) {
	dir := t.TempDir()
	if err := os.WriteFile(filepath.Join(dir, "Local State"), []byte(localState), 0o600); err != nil {
		t.Fatal(err)
	}

	tests := []struct {
		email   string
		want    string
		wantOK  bool
		dataDir string
	}{
		{"me@gmail.com", "Default", true, dir},
		{"me@company.com", "Profile 1", true, dir},
		{"other@example.com", "", false, dir},
		{"", "", false, dir},
		{"me@gmail.com", "", false, filepath.Join(dir, "missing")},
	}
	for _, tt := range tests {
		got, ok := ProfileFor(tt.dataDir, tt.email)
		if got != tt.want || ok != tt.wantOK {
			t.Errorf("ProfileFor(%q) = %q, %v; want %q, %v", tt.email, got, ok, tt.want, tt.wantOK)
		}
	}
}

func TestMeetURL(t *testing.T) {
	tests := []struct{ raw, email, want string }{
		{"https://meet.google.com/abc-defg-hij", "me@gmail.com", "https://meet.google.com/abc-defg-hij?authuser=me%40gmail.com"},
		{"https://meet.google.com/abc-defg-hij?hs=1", "me@gmail.com", "https://meet.google.com/abc-defg-hij?authuser=me%40gmail.com&hs=1"},
		{"https://meet.google.com/abc-defg-hij", "", "https://meet.google.com/abc-defg-hij"},
	}
	for _, tt := range tests {
		if got := MeetURL(tt.raw, tt.email); got != tt.want {
			t.Errorf("MeetURL(%q, %q) = %q, want %q", tt.raw, tt.email, got, tt.want)
		}
	}
}

func TestFindUsesOverride(t *testing.T) {
	inst, err := Find("/opt/custom/chrome")
	if err != nil {
		t.Fatal(err)
	}
	if inst.Binary != "/opt/custom/chrome" {
		t.Errorf("Binary = %q", inst.Binary)
	}
}
