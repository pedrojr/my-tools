package autostart

import (
	"strings"
	"testing"
)

func TestDesktopEntryQuotesExec(t *testing.T) {
	got := desktopEntry(`/home/me/my apps/g"meet`)
	want := `Exec="/home/me/my apps/g\"meet"` + "\n"
	if !strings.Contains(got, want) {
		t.Errorf("entry does not contain %q:\n%s", want, got)
	}
}

func TestLaunchAgentEscapesPath(t *testing.T) {
	got := launchAgent("/Applications/A&B/gmeet")
	if !strings.Contains(got, "<string>/Applications/A&amp;B/gmeet</string>") {
		t.Errorf("path not escaped:\n%s", got)
	}
	if !strings.Contains(got, "<string>"+appID+"</string>") {
		t.Errorf("label missing:\n%s", got)
	}
}
