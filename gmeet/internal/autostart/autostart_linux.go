package autostart

import (
	"os"
	"path/filepath"
)

func entryPath() (string, error) {
	cfg, err := os.UserConfigDir()
	if err != nil {
		return "", err
	}
	return filepath.Join(cfg, "autostart", appName+".desktop"), nil
}

func entry(exe string) string { return desktopEntry(exe) }
