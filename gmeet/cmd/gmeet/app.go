package main

import (
	"context"
	"errors"
	"fmt"
	"log/slog"
	"net/url"
	"os"
	"sync"
	"time"

	"fyne.io/fyne/v2"
	"fyne.io/fyne/v2/lang"
	"golang.org/x/oauth2"

	"github.com/pedrojr/gmeet/internal/auth"
	"github.com/pedrojr/gmeet/internal/autostart"
	"github.com/pedrojr/gmeet/internal/browser"
	"github.com/pedrojr/gmeet/internal/calendar"
	"github.com/pedrojr/gmeet/internal/config"
	"github.com/pedrojr/gmeet/internal/scheduler"
)

const (
	tickEvery    = 15 * time.Second
	syncEvery    = 2 * time.Minute
	lookAhead    = 24 * time.Hour
	loginTimeout = 5 * time.Minute
	maxTitleLen  = 40
)

// tray holds the state behind the tray menu.
type tray struct {
	ui    fyne.App
	dir   string
	log   *slog.Logger
	store auth.Store

	// mu guards the fields below. Fyne calls menu actions on its own
	// goroutine while loop runs on another.
	mu          sync.Mutex
	cfg         config.Config
	cal         *calendar.Client
	events      []calendar.Event
	lastSync    time.Time
	syncFailed  bool
	cancelLogin context.CancelFunc
	sched       *scheduler.Scheduler

	menu          *fyne.Menu
	statusItem    *fyne.MenuItem
	openNextItem  *fyne.MenuItem
	accountItem   *fyne.MenuItem
	autostartItem *fyne.MenuItem
	pauseItem     *fyne.MenuItem
}

func newTray(ui fyne.App, dir string, cfg config.Config, log *slog.Logger) *tray {
	return &tray{
		ui:    ui,
		dir:   dir,
		log:   log,
		store: auth.Store{Dir: dir},
		cfg:   cfg,
		sched: scheduler.New(cfg.Lead()),
	}
}

// english maps each message key to its English text. It is the fallback for
// system languages gmeet has no translation for.
var english = map[string]string{}

// tr returns the translation of key, formatted with args.
func tr(key string, args ...any) string {
	fallback, ok := english[key]
	if !ok {
		fallback = key
	}
	text := lang.LocalizeKey(key, fallback)
	if len(args) == 0 {
		return text
	}
	return fmt.Sprintf(text, args...)
}

func (a *tray) buildMenu() *fyne.Menu {
	a.statusItem = fyne.NewMenuItem(tr("status.signedOut"), nil)
	a.statusItem.Disabled = true

	a.openNextItem = fyne.NewMenuItem(tr("menu.openNext"), a.openNext)
	a.openNextItem.Disabled = true

	a.accountItem = fyne.NewMenuItem(tr("menu.signIn"), a.toggleAccount)

	a.autostartItem = fyne.NewMenuItem(tr("menu.autostart"), a.toggleAutostart)
	if on, err := autostart.Enabled(); err != nil {
		a.log.Warn("cannot read the startup setting", "err", err)
	} else {
		a.autostartItem.Checked = on
	}

	a.pauseItem = fyne.NewMenuItem(tr("menu.pause"), a.togglePause)
	a.pauseItem.Checked = a.cfg.Paused

	quit := fyne.NewMenuItem(tr("menu.quit"), a.ui.Quit)
	quit.IsQuit = true

	a.menu = fyne.NewMenu("gmeet",
		a.statusItem,
		a.openNextItem,
		fyne.NewMenuItemSeparator(),
		a.accountItem,
		a.autostartItem,
		a.pauseItem,
		fyne.NewMenuItemSeparator(),
		quit,
	)
	return a.menu
}

// restoreSession reuses the token saved by a previous run, if there is one.
func (a *tray) restoreSession(ctx context.Context) {
	tok, err := a.store.Load()
	if err != nil {
		if !errors.Is(err, auth.ErrNoToken) {
			a.log.Warn("cannot load the saved token", "err", err)
		}
		return
	}
	oauthCfg, err := auth.LoadConfig(a.dir)
	if err != nil {
		a.log.Warn("saved token ignored", "err", err)
		return
	}

	a.mu.Lock()
	a.cal = &calendar.Client{HTTP: oauthCfg.Client(ctx, tok)}
	a.mu.Unlock()
}

// loop syncs the calendar and opens the meetings that are due until ctx ends.
func (a *tray) loop(ctx context.Context) {
	ticker := time.NewTicker(tickEvery)
	defer ticker.Stop()
	for {
		a.tick(ctx)
		select {
		case <-ctx.Done():
			return
		case <-ticker.C:
		}
	}
}

func (a *tray) tick(ctx context.Context) {
	a.mu.Lock()
	cal := a.cal
	stale := time.Since(a.lastSync) >= syncEvery
	a.mu.Unlock()

	if cal != nil && stale {
		a.sync(ctx, cal)
	}

	a.mu.Lock()
	var due []calendar.Event
	if a.cal != nil && !a.cfg.Paused {
		due = a.sched.Due(a.events, time.Now())
	}
	a.mu.Unlock()

	for _, e := range due {
		a.open(e)
	}
	a.refreshMenu()
}

func (a *tray) sync(ctx context.Context, cal *calendar.Client) {
	now := time.Now()
	events, err := cal.Upcoming(ctx, now, now.Add(lookAhead))

	var revoked *oauth2.RetrieveError
	if errors.Is(err, calendar.ErrUnauthorized) || (errors.As(err, &revoked) && revoked.ErrorCode == "invalid_grant") {
		a.log.Warn("token rejected, signing out", "err", err)
		a.signOut()
		a.notify(tr("notify.sessionExpired.title"), tr("notify.sessionExpired.body"))
		return
	}

	a.mu.Lock()
	defer a.mu.Unlock()
	a.lastSync = now
	a.syncFailed = err != nil
	if err != nil {
		// Keep the last known events: a network blip must not hide a meeting.
		a.log.Warn("calendar sync failed", "err", err)
		return
	}
	a.events = events
}

// open shows the meeting in the Chrome profile of the calendar account. If
// Chrome cannot be started it falls back to the default browser.
func (a *tray) open(e calendar.Event) {
	a.mu.Lock()
	email, chromePath := a.cfg.Email, a.cfg.ChromePath
	a.mu.Unlock()

	link := browser.MeetURL(e.MeetURL, email)

	err := func() error {
		inst, err := browser.Find(chromePath)
		if err != nil {
			return err
		}
		profile, ok := browser.ProfileFor(inst.UserDataDir, email)
		if !ok {
			a.log.Info("no Chrome profile for the account, using the last active one")
		}
		return browser.Open(inst, profile, link)
	}()
	if err != nil {
		a.log.Warn("cannot start Chrome, using the default browser", "err", err)
		err = a.openDefault(link)
	}
	if err != nil {
		a.log.Error("cannot open the meeting", "event", e.ID, "err", err)
		a.notify(tr("notify.openFailed"), err.Error())
		return
	}

	a.log.Info("meeting opened", "event", e.ID, "start", e.Start)
	a.notify(tr("notify.opening"), title(e))
}

func (a *tray) openDefault(link string) error {
	u, err := url.Parse(link)
	if err != nil {
		return err
	}
	return a.ui.OpenURL(u)
}

// openNext opens the next meeting without waiting for its lead time.
func (a *tray) openNext() {
	a.mu.Lock()
	e, ok := scheduler.Next(a.events, time.Now())
	if ok {
		a.sched.MarkOpened(e)
	}
	a.mu.Unlock()

	if ok {
		go a.open(e)
	}
}

// toggleAccount signs in, cancels a sign-in in progress, or signs out.
func (a *tray) toggleAccount() {
	a.mu.Lock()
	signedIn := a.cal != nil
	cancel := a.cancelLogin
	a.mu.Unlock()

	switch {
	case cancel != nil:
		cancel()
	case signedIn:
		a.signOut()
		a.refreshMenu()
	default:
		go a.signIn()
	}
}

func (a *tray) signIn() {
	oauthCfg, err := auth.LoadConfig(a.dir)
	if errors.Is(err, auth.ErrNoCredentials) {
		a.notify(tr("notify.noCredentials.title"), tr("notify.noCredentials.body", a.dir))
		return
	}
	if err != nil {
		a.log.Error("cannot load the OAuth client", "err", err)
		a.notify(tr("notify.signInFailed"), err.Error())
		return
	}

	ctx, cancel := context.WithTimeout(context.Background(), loginTimeout)
	a.mu.Lock()
	a.cancelLogin = cancel
	a.mu.Unlock()
	a.refreshMenu()

	tok, email, err := a.login(ctx, oauthCfg)

	cancel()
	a.mu.Lock()
	a.cancelLogin = nil
	a.mu.Unlock()

	switch {
	case errors.Is(err, context.Canceled):
		// The user gave up from the menu.
	case err != nil:
		a.log.Error("sign-in failed", "err", err)
		a.notify(tr("notify.signInFailed"), err.Error())
	default:
		a.mu.Lock()
		a.cfg.Email = email
		// The client outlives the login, so it cannot use the login context.
		a.cal = &calendar.Client{HTTP: oauthCfg.Client(context.Background(), tok)}
		a.lastSync = time.Time{}
		cfg := a.cfg
		a.mu.Unlock()

		if err := config.Save(a.dir, cfg); err != nil {
			a.log.Warn("cannot save the config", "err", err)
		}
		a.tick(context.Background())
		return
	}
	a.refreshMenu()
}

func (a *tray) login(ctx context.Context, oauthCfg *oauth2.Config) (*oauth2.Token, string, error) {
	tok, err := auth.Login(ctx, oauthCfg, a.openDefault)
	if err != nil {
		return nil, "", err
	}
	email, err := auth.Email(ctx, oauthCfg.Client(ctx, tok))
	if err != nil {
		return nil, "", err
	}
	if err := a.store.Save(tok); err != nil {
		return nil, "", err
	}
	return tok, email, nil
}

func (a *tray) signOut() {
	if err := a.store.Delete(); err != nil {
		a.log.Warn("cannot delete the token", "err", err)
	}

	a.mu.Lock()
	a.cal = nil
	a.events = nil
	a.syncFailed = false
	a.cfg.Email = ""
	cfg := a.cfg
	a.mu.Unlock()

	if err := config.Save(a.dir, cfg); err != nil {
		a.log.Warn("cannot save the config", "err", err)
	}
}

func (a *tray) toggleAutostart() {
	on, err := autostart.Enabled()
	if err == nil {
		if on {
			err = autostart.Disable()
		} else {
			var exe string
			if exe, err = os.Executable(); err == nil {
				err = autostart.Enable(exe)
			}
		}
	}
	if err != nil {
		a.log.Error("cannot change the startup setting", "err", err)
		a.notify(tr("notify.autostartFailed"), err.Error())
		return
	}

	fyne.Do(func() {
		a.autostartItem.Checked = !on
		a.menu.Refresh()
	})
}

func (a *tray) togglePause() {
	a.mu.Lock()
	a.cfg.Paused = !a.cfg.Paused
	cfg := a.cfg
	a.mu.Unlock()

	if err := config.Save(a.dir, cfg); err != nil {
		a.log.Warn("cannot save the config", "err", err)
	}
	a.refreshMenu()
}

// refreshMenu updates the labels to match the current state.
func (a *tray) refreshMenu() {
	a.mu.Lock()
	signedIn := a.cal != nil
	signingIn := a.cancelLogin != nil
	email := a.cfg.Email
	paused := a.cfg.Paused
	failed := a.syncFailed
	next, hasNext := scheduler.Next(a.events, time.Now())
	a.mu.Unlock()

	status := tr("status.signedOut")
	switch {
	case !signedIn:
	case hasNext:
		status = tr("status.next", title(next), next.Start.Local().Format("15:04"))
	case failed:
		status = tr("status.error")
	default:
		status = tr("status.noMeetings")
	}

	account := tr("menu.signIn")
	switch {
	case signingIn:
		account = tr("menu.signingIn")
	case signedIn:
		account = tr("menu.signOut", email)
	}

	fyne.Do(func() {
		a.statusItem.Label = status
		a.openNextItem.Disabled = !hasNext
		a.accountItem.Label = account
		a.pauseItem.Checked = paused
		a.menu.Refresh()
	})
}

func (a *tray) notify(heading, body string) {
	fyne.Do(func() {
		a.ui.SendNotification(fyne.NewNotification(heading, body))
	})
}

// title returns the event title shortened to fit a menu line.
func title(e calendar.Event) string {
	if e.Title == "" {
		return tr("notify.untitled")
	}
	r := []rune(e.Title)
	if len(r) <= maxTitleLen {
		return e.Title
	}
	return string(r[:maxTitleLen-1]) + "…"
}
