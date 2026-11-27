BINARY := gmeet
PKG    := ./cmd/gmeet
LDFLAGS := -s -w

ifeq ($(OS),Windows_NT)
	BINARY := gmeet.exe
	# Without this flag Windows opens a console window next to the tray icon.
	LDFLAGS += -H=windowsgui
endif

.PHONY: build run test lint vet-all icon package clean

build: ## Build the binary into bin/
	go build -ldflags "$(LDFLAGS)" -o bin/$(BINARY) $(PKG)

run: ## Run from source
	go run $(PKG)

test: ## Run the tests with the race detector
	go test -race -cover ./...

lint: ## Run golangci-lint
	golangci-lint run

vet-all: ## Vet the platform-specific code for every supported system
	GOOS=windows go vet ./internal/...
	GOOS=darwin go vet ./internal/...
	GOOS=linux go vet ./internal/...

icon: ## Regenerate the icon
	go run ./tools/genicon cmd/gmeet/Icon.png

package: ## Build a distributable package for the current system (needs the fyne tool)
	go run fyne.io/tools/cmd/fyne@latest package --release --src $(PKG)

clean:
	rm -rf bin dist
