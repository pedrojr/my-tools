package browser

import (
	"os"
	"path/filepath"
)

func candidates() []Install {
	local := os.Getenv("LOCALAPPDATA")
	userData := filepath.Join(local, "Google", "Chrome", "User Data")

	var out []Install
	for _, root := range []string{os.Getenv("ProgramFiles"), os.Getenv("ProgramFiles(x86)"), local} {
		if root == "" {
			continue
		}
		out = append(out, Install{
			Binary:      filepath.Join(root, "Google", "Chrome", "Application", "chrome.exe"),
			UserDataDir: userData,
		})
	}
	return out
}
