package auth

import (
	"encoding/json"
	"errors"
	"io/fs"
	"os"
	"path/filepath"

	"github.com/zalando/go-keyring"
	"golang.org/x/oauth2"
)

const (
	keyringService = "gmeet"
	keyringUser    = "oauth-token"
	tokenFile      = "token.json"
)

// ErrNoToken means the user has not signed in.
var ErrNoToken = errors.New("auth: no stored token")

// Store keeps the OAuth token in the operating system keyring. When no
// keyring is available (for example a Linux session without a Secret Service)
// it falls back to a file in Dir readable only by the user.
type Store struct {
	Dir string
}

func (s Store) path() string { return filepath.Join(s.Dir, tokenFile) }

// Save stores tok, replacing any previous token.
func (s Store) Save(tok *oauth2.Token) error {
	data, err := json.Marshal(tok)
	if err != nil {
		return err
	}
	if err := keyring.Set(keyringService, keyringUser, string(data)); err == nil {
		_ = os.Remove(s.path())
		return nil
	}
	return os.WriteFile(s.path(), data, 0o600)
}

// Load returns the stored token or ErrNoToken.
func (s Store) Load() (*oauth2.Token, error) {
	var data []byte
	if secret, err := keyring.Get(keyringService, keyringUser); err == nil {
		data = []byte(secret)
	} else {
		data, err = os.ReadFile(s.path())
		if errors.Is(err, fs.ErrNotExist) {
			return nil, ErrNoToken
		}
		if err != nil {
			return nil, err
		}
	}

	var tok oauth2.Token
	if err := json.Unmarshal(data, &tok); err != nil {
		return nil, err
	}
	return &tok, nil
}

// Delete removes the token from the keyring and from disk.
func (s Store) Delete() error {
	// A failure here means there is no entry or no usable keyring. Either
	// way the token can only be left in the file.
	_ = keyring.Delete(keyringService, keyringUser)
	if err := os.Remove(s.path()); err != nil && !errors.Is(err, fs.ErrNotExist) {
		return err
	}
	return nil
}
