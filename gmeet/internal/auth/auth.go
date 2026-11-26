// Package auth signs the user in to Google with the OAuth 2.0 flow for
// installed apps (loopback redirect with PKCE) and stores the resulting token.
package auth

import (
	"context"
	"crypto/rand"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"time"

	"golang.org/x/oauth2"
)

// CredentialsFile is the name of the OAuth client file gmeet looks for in its
// config directory. It is the JSON downloaded from the Google Cloud console
// for a client of type "Desktop app".
const CredentialsFile = "credentials.json"

// DefaultClientID and DefaultClientSecret can be set at build time with
// -ldflags "-X" so a distributed binary works without credentials.json.
var (
	DefaultClientID     string
	DefaultClientSecret string
)

// ErrNoCredentials means there is no OAuth client to sign in with.
var ErrNoCredentials = errors.New("auth: no OAuth client credentials")

var (
	scopes = []string{
		"https://www.googleapis.com/auth/calendar.events.readonly",
		"https://www.googleapis.com/auth/userinfo.email",
	}
	endpoint = oauth2.Endpoint{
		AuthURL:  "https://accounts.google.com/o/oauth2/v2/auth",
		TokenURL: "https://oauth2.googleapis.com/token",
	}
	userinfoURL = "https://openidconnect.googleapis.com/v1/userinfo"
)

// LoadConfig builds the OAuth config from credentials.json in dir, falling
// back to the client compiled into the binary.
func LoadConfig(dir string) (*oauth2.Config, error) {
	id, secret := DefaultClientID, DefaultClientSecret

	data, err := os.ReadFile(filepath.Join(dir, CredentialsFile))
	switch {
	case err == nil:
		var file struct {
			Installed struct {
				ClientID     string `json:"client_id"`
				ClientSecret string `json:"client_secret"`
			} `json:"installed"`
		}
		if err := json.Unmarshal(data, &file); err != nil {
			return nil, fmt.Errorf("auth: parse %s: %w", CredentialsFile, err)
		}
		if file.Installed.ClientID == "" {
			return nil, fmt.Errorf("auth: %s is not a \"Desktop app\" OAuth client", CredentialsFile)
		}
		id, secret = file.Installed.ClientID, file.Installed.ClientSecret
	case !errors.Is(err, fs.ErrNotExist):
		return nil, err
	}

	if id == "" {
		return nil, ErrNoCredentials
	}
	return &oauth2.Config{
		ClientID:     id,
		ClientSecret: secret,
		Endpoint:     endpoint,
		Scopes:       scopes,
	}, nil
}

// Login runs the authorization flow. It starts a server on a random loopback
// port, calls open with the consent URL and waits for Google to redirect the
// browser back. Cancel ctx to give up.
func Login(ctx context.Context, cfg *oauth2.Config, open func(url string) error) (*oauth2.Token, error) {
	var lc net.ListenConfig
	ln, err := lc.Listen(ctx, "tcp", "127.0.0.1:0")
	if err != nil {
		return nil, err
	}

	c := *cfg
	c.RedirectURL = fmt.Sprintf("http://127.0.0.1:%d/callback", ln.Addr().(*net.TCPAddr).Port)

	state, err := randomState()
	if err != nil {
		_ = ln.Close()
		return nil, err
	}
	verifier := oauth2.GenerateVerifier()

	type result struct {
		code string
		err  error
	}
	done := make(chan result, 1)

	mux := http.NewServeMux()
	mux.HandleFunc("/callback", func(w http.ResponseWriter, r *http.Request) {
		q := r.URL.Query()
		var res result
		switch {
		case q.Get("state") != state:
			res.err = errors.New("auth: state mismatch in callback")
		case q.Get("error") != "":
			res.err = fmt.Errorf("auth: authorization denied: %s", q.Get("error"))
		case q.Get("code") == "":
			res.err = errors.New("auth: callback without code")
		default:
			res.code = q.Get("code")
		}

		w.Header().Set("Content-Type", "text/html; charset=utf-8")
		if res.err != nil {
			w.WriteHeader(http.StatusBadRequest)
			_, _ = fmt.Fprint(w, "<p>gmeet: sign-in failed. You can close this tab and try again.</p>")
		} else {
			_, _ = fmt.Fprint(w, "<p>gmeet: signed in. You can close this tab.</p>")
		}

		select {
		case done <- res:
		default:
		}
	})

	srv := &http.Server{Handler: mux, ReadHeaderTimeout: 10 * time.Second}
	go func() { _ = srv.Serve(ln) }()
	defer func() { _ = srv.Close() }()

	consentURL := c.AuthCodeURL(state,
		oauth2.AccessTypeOffline,
		oauth2.S256ChallengeOption(verifier),
		oauth2.SetAuthURLParam("prompt", "consent"),
	)
	if err := open(consentURL); err != nil {
		return nil, fmt.Errorf("auth: open browser: %w", err)
	}

	select {
	case res := <-done:
		if res.err != nil {
			return nil, res.err
		}
		return c.Exchange(ctx, res.code, oauth2.VerifierOption(verifier))
	case <-ctx.Done():
		return nil, ctx.Err()
	}
}

// Email returns the address of the account client is authenticated as.
func Email(ctx context.Context, client *http.Client) (string, error) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, userinfoURL, nil)
	if err != nil {
		return "", err
	}
	resp, err := client.Do(req)
	if err != nil {
		return "", err
	}
	defer func() { _ = resp.Body.Close() }()

	if resp.StatusCode != http.StatusOK {
		return "", fmt.Errorf("auth: userinfo returned %s", resp.Status)
	}
	var info struct {
		Email string `json:"email"`
	}
	if err := json.NewDecoder(resp.Body).Decode(&info); err != nil {
		return "", err
	}
	if info.Email == "" {
		return "", errors.New("auth: userinfo has no email")
	}
	return info.Email, nil
}

func randomState() (string, error) {
	b := make([]byte, 24)
	if _, err := rand.Read(b); err != nil {
		return "", err
	}
	return base64.RawURLEncoding.EncodeToString(b), nil
}
