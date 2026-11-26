package browser

import (
	"os"
	"os/exec"
	"path/filepath"
)

func candidates() []Install {
	cfg, err := os.UserConfigDir()
	if err != nil {
		return nil
	}
	names := []struct{ bin, dataDir string }{
		{"google-chrome", "google-chrome"},
		{"google-chrome-stable", "google-chrome"},
		{"chromium", "chromium"},
		{"chromium-browser", "chromium"},
	}

	var out []Install
	for _, n := range names {
		if path, err := exec.LookPath(n.bin); err == nil {
			out = append(out, Install{Binary: path, UserDataDir: filepath.Join(cfg, n.dataDir)})
		}
	}
	return out
}
