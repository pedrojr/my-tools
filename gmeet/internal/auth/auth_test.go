package auth

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/zalando/go-keyring"
	"golang.org/x/oauth2"
)

func TestLoadConfig(t *testing.T) {
	t.Run("no credentials", func(t *testing.T) {
		if _, err := LoadConfig(t.TempDir()); !errors.Is(err, ErrNoCredentials) {
			t.Errorf("err = %v, want ErrNoCredentials", err)
		}
	})

	t.Run("desktop client file", func(t *testing.T) {
		dir := t.TempDir()
		body := `{"installed":{"client_id":"id-1","client_secret":"secret-1"}}`
		if err := os.WriteFile(filepath.Join(dir, CredentialsFile), []byte(body), 0o600); err != nil {
			t.Fatal(err)
		}
		cfg, err := LoadConfig(dir)
		if err != nil {
			t.Fatal(err)
		}
		if cfg.ClientID != "id-1" || cfg.ClientSecret != "secret-1" {
			t.Errorf("got client %q/%q", cfg.ClientID, cfg.ClientSecret)
		}
	})

	t.Run("web client file is rejected", func(t *testing.T) {
		dir := t.TempDir()
		body := `{"web":{"client_id":"id-1"}}`
		if err := os.WriteFile(filepath.Join(dir, CredentialsFile), []byte(body), 0o600); err != nil {
			t.Fatal(err)
		}
		if _, err := LoadConfig(dir); err == nil {
			t.Error("expected an error")
		}
	})
}

// fakeGoogle serves a token endpoint that accepts the code "good-code".
func fakeGoogle(t *testing.T) *oauth2.Config {
	t.Helper()
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if err := r.ParseForm(); err != nil || r.Form.Get("code") != "good-code" || r.Form.Get("code_verifier") == "" {
			http.Error(w, `{"error":"invalid_grant"}`, http.StatusBadRequest)
			return
		}
		w.Header().Set("Content-Type", "application/json")
		_, _ = w.Write([]byte(`{"access_token":"at","refresh_token":"rt","token_type":"Bearer","expires_in":3600}`))
	}))
	t.Cleanup(srv.Close)
	return &oauth2.Config{
		ClientID: "id",
		Endpoint: oauth2.Endpoint{AuthURL: srv.URL + "/auth", TokenURL: srv.URL + "/token"},
	}
}

// browser returns an open function that behaves like a user approving the
// consent screen: it calls the redirect URI with the given query overrides.
func browser(t *testing.T, override url.Values) func(string) error {
	t.Helper()
	return func(consent string) error {
		u, err := url.Parse(consent)
		if err != nil {
			return err
		}
		q := url.Values{"state": {u.Query().Get("state")}, "code": {"good-code"}}
		for k, v := range override {
			q[k] = v
		}
		go func() {
			resp, err := http.Get(u.Query().Get("redirect_uri") + "?" + q.Encode())
			if err == nil {
				_ = resp.Body.Close()
			}
		}()
		return nil
	}
}

func TestLogin(t *testing.T) {
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()

	t.Run("success", func(t *testing.T) {
		tok, err := Login(ctx, fakeGoogle(t), browser(t, nil))
		if err != nil {
			t.Fatal(err)
		}
		if tok.AccessToken != "at" || tok.RefreshToken != "rt" {
			t.Errorf("got token %+v", tok)
		}
	})

	t.Run("state mismatch", func(t *testing.T) {
		_, err := Login(ctx, fakeGoogle(t), browser(t, url.Values{"state": {"forged"}}))
		if err == nil {
			t.Error("expected an error")
		}
	})

	t.Run("user denies", func(t *testing.T) {
		_, err := Login(ctx, fakeGoogle(t), browser(t, url.Values{"error": {"access_denied"}}))
		if err == nil {
			t.Error("expected an error")
		}
	})

	t.Run("cancelled", func(t *testing.T) {
		ctx, cancel := context.WithCancel(ctx)
		cancel()
		_, err := Login(ctx, fakeGoogle(t), func(string) error { return nil })
		if !errors.Is(err, context.Canceled) {
			t.Errorf("err = %v, want context.Canceled", err)
		}
	})
}

func TestEmail(t *testing.T) {
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		_, _ = w.Write([]byte(`{"email":"a@example.com"}`))
	}))
	defer srv.Close()

	old := userinfoURL
	userinfoURL = srv.URL
	defer func() { userinfoURL = old }()

	got, err := Email(context.Background(), srv.Client())
	if err != nil {
		t.Fatal(err)
	}
	if got != "a@example.com" {
		t.Errorf("Email() = %q", got)
	}
}

func TestStore(t *testing.T) {
	keyring.MockInit()
	s := Store{Dir: t.TempDir()}

	if _, err := s.Load(); !errors.Is(err, ErrNoToken) {
		t.Fatalf("Load() on empty store: err = %v, want ErrNoToken", err)
	}
	if err := s.Save(&oauth2.Token{AccessToken: "at", RefreshToken: "rt"}); err != nil {
		t.Fatal(err)
	}
	tok, err := s.Load()
	if err != nil {
		t.Fatal(err)
	}
	if tok.RefreshToken != "rt" {
		t.Errorf("RefreshToken = %q", tok.RefreshToken)
	}
	if err := s.Delete(); err != nil {
		t.Fatal(err)
	}
	if _, err := s.Load(); !errors.Is(err, ErrNoToken) {
		t.Errorf("Load() after Delete: err = %v, want ErrNoToken", err)
	}
}

func TestStoreFallsBackToFile(t *testing.T) {
	keyring.MockInitWithError(errors.New("no keyring"))
	s := Store{Dir: t.TempDir()}

	if err := s.Save(&oauth2.Token{RefreshToken: "rt"}); err != nil {
		t.Fatal(err)
	}
	tok, err := s.Load()
	if err != nil {
		t.Fatal(err)
	}
	if tok.RefreshToken != "rt" {
		t.Errorf("RefreshToken = %q", tok.RefreshToken)
	}
	if err := s.Delete(); err != nil {
		t.Fatal(err)
	}
	if _, err := s.Load(); !errors.Is(err, ErrNoToken) {
		t.Errorf("Load() after Delete: err = %v, want ErrNoToken", err)
	}
}
