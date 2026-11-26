package main

import (
	"encoding/json"
	"strings"
	"testing"
)

// Every translation must have the same keys and format verbs as English,
// otherwise a menu line shows a raw key or a broken "%!s" in that language.
func TestTranslationsMatchEnglish(t *testing.T) {
	load := func(name string) map[string]string {
		data, err := translations.ReadFile("translations/" + name)
		if err != nil {
			t.Fatal(err)
		}
		var m map[string]string
		if err := json.Unmarshal(data, &m); err != nil {
			t.Fatalf("%s: %v", name, err)
		}
		return m
	}

	en := load("en.json")
	files, err := translations.ReadDir("translations")
	if err != nil {
		t.Fatal(err)
	}
	for _, f := range files {
		if f.Name() == "en.json" {
			continue
		}
		other := load(f.Name())
		if len(other) != len(en) {
			t.Errorf("%s has %d keys, en.json has %d", f.Name(), len(other), len(en))
		}
		for key, text := range en {
			got, ok := other[key]
			if !ok {
				t.Errorf("%s: missing key %q", f.Name(), key)
				continue
			}
			if strings.Count(got, "%s") != strings.Count(text, "%s") {
				t.Errorf("%s: %q has a different number of %%s than English", f.Name(), key)
			}
		}
	}
}
