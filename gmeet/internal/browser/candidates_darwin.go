package browser

import (
	"os"
	"path/filepath"
)

func candidates() []Install {
	home, err := os.UserHomeDir()
	if err != nil {
		return nil
	}
	const bin = "Google Chrome.app/Contents/MacOS/Google Chrome"
	userData := filepath.Join(home, "Library", "Application Support", "Google", "Chrome")

	return []Install{
		{Binary: filepath.Join("/Applications", bin), UserDataDir: userData},
		{Binary: filepath.Join(home, "Applications", bin), UserDataDir: userData},
	}
}
