// Command gmeet lives in the system tray and opens Google Meet calls in
// Chrome a few minutes before they start.
package main

import (
	"context"
	"embed"
	"encoding/json"
	"io"
	"log/slog"
	"os"
	"path/filepath"

	"fyne.io/fyne/v2"
	fyneapp "fyne.io/fyne/v2/app"
	"fyne.io/fyne/v2/driver/desktop"
	"fyne.io/fyne/v2/lang"
	"github.com/gofrs/flock"

	"github.com/pedrojr/gmeet/internal/auth"
	"github.com/pedrojr/gmeet/internal/config"
)

const (
	appID       = "io.github.pedrojr.gmeet"
	logFile     = "gmeet.log"
	lockFile    = "gmeet.lock"
	maxLogBytes = 1 << 20
)

//go:embed Icon.png
var iconPNG []byte

//go:embed translations
var translations embed.FS

func main() {
	os.Exit(run())
}

// run returns the exit code. It exists so deferred cleanup runs before exit.
func run() int {
	dir, err := config.Dir()
	if err != nil {
		slog.Error("cannot create the config directory", "err", err)
		return 1
	}

	logger, closeLog := newLogger(dir)
	defer closeLog()

	// A second instance would open every meeting twice.
	lock := flock.New(filepath.Join(dir, lockFile))
	if locked, err := lock.TryLock(); err != nil || !locked {
		logger.Info("gmeet is already running", "err", err)
		return 0
	}
	defer func() { _ = lock.Unlock() }()

	cfg, err := config.Load(dir)
	if err != nil {
		logger.Warn("config ignored, using defaults", "err", err)
	}

	ui := fyneapp.NewWithID(appID)
	desk, ok := ui.(desktop.App)
	if !ok {
		logger.Error("this platform has no system tray")
		return 1
	}
	if err := lang.AddTranslationsFS(translations, "translations"); err != nil {
		logger.Warn("translations not loaded", "err", err)
	}
	if data, err := translations.ReadFile("translations/en.json"); err == nil {
		_ = json.Unmarshal(data, &english)
	}

	// Release builds carry the OAuth client as package metadata.
	if meta := ui.Metadata().Custom; auth.DefaultClientID == "" {
		auth.DefaultClientID = meta["OAuthClientID"]
		auth.DefaultClientSecret = meta["OAuthClientSecret"]
	}

	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()

	a := newTray(ui, dir, cfg, logger)
	// The menu comes first: setting it is what creates the tray.
	desk.SetSystemTrayMenu(a.buildMenu())
	desk.SetSystemTrayIcon(fyne.NewStaticResource("Icon.png", iconPNG))

	// No window is ever created, so gmeet has no taskbar or dock entry.
	ui.Lifecycle().SetOnStarted(func() {
		a.restoreSession(ctx)
		go a.loop(ctx)
	})
	ui.Run()
	return 0
}

// newLogger logs to a file because the Windows build has no console.
func newLogger(dir string) (*slog.Logger, func()) {
	path := filepath.Join(dir, logFile)
	if info, err := os.Stat(path); err == nil && info.Size() > maxLogBytes {
		_ = os.Remove(path)
	}
	f, err := os.OpenFile(path, os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0o600)
	if err != nil {
		return slog.New(slog.NewTextHandler(io.Discard, nil)), func() {}
	}
	return slog.New(slog.NewTextHandler(f, nil)), func() { _ = f.Close() }
}
