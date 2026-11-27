// Package autostart registers gmeet to start when the user logs in.
//
// Windows uses the per-user Run registry key, macOS a LaunchAgent and Linux
// an XDG autostart entry. None of them needs administrator rights.
package autostart

import (
	"encoding/xml"
	"strings"
)

const (
	appName = "gmeet"
	appID   = "io.github.pedrojr.gmeet"
)

// desktopEntry returns the XDG autostart file that runs exe.
func desktopEntry(exe string) string {
	// The Exec key needs these characters escaped inside double quotes.
	quoted := strings.NewReplacer(`\`, `\\`, `"`, `\"`, "`", "\\`", `$`, `\$`).Replace(exe)

	return "[Desktop Entry]\n" +
		"Type=Application\n" +
		"Name=" + appName + "\n" +
		"Comment=Opens Google Meet calls before they start\n" +
		"Exec=\"" + quoted + "\"\n" +
		"Terminal=false\n" +
		"X-GNOME-Autostart-enabled=true\n"
}

// launchAgent returns the launchd property list that runs exe at login.
func launchAgent(exe string) string {
	var escaped strings.Builder
	_ = xml.EscapeText(&escaped, []byte(exe))

	return `<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>` + appID + `</string>
	<key>ProgramArguments</key>
	<array>
		<string>` + escaped.String() + `</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
</dict>
</plist>
`
}
