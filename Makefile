.DEFAULT_GOAL := help
OUT := $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)
.PHONY: help setup build fmt format lint test check demo demo-freenet demo-peers clean release-build release-check release bench
help: ## Show local tasks
	@awk -F ':.*## ' '/^[a-z-]+:.*## / { printf "%-18s%s\n", $$1, $$2 }' Makefile
setup: ## Check tools and fetch locked dependencies
	rustc --version
	cargo fmt --version
	cargo clippy --version
	python3 --version
	openssl version
	cargo fetch --locked
build: ## Compile the debug CLI
	cargo build --locked
fmt: ## Apply rustfmt
	cargo fmt --all
format: fmt ## Alias for fmt
lint: ## Check formatting and Clippy
	cargo fmt --all -- --check
	cargo clippy --locked --workspace --all-targets -- -D warnings
test: build test-feed lighthouse demo-feed ## Run Rust, gateway and adapter tests
	cargo test --locked --workspace
	python3 -B scripts/test_adapter.py
	python3 -B scripts/test_gateway.py "$(OUT)/debug/yhteys"
	python3 -B scripts/test_delivery.py "$(OUT)/debug/yhteys"
check: lint test demo ## Verify tests and synthetic end-to-end demo
demo: build ## Loopback TLS and mock Freenet gateway
	python3 scripts/demo.py "$(OUT)/debug/yhteys"
demo-freenet: build ## Isolated Linux namespace with real Freenet and fdev
	unshare -Urn python3 scripts/demo.py "$(OUT)/debug/yhteys" --live
demo-peers: build ## Publish on two private Berth nodes and read on a third
	python3 scripts/peers.py "$(OUT)/debug/yhteys"
release-build: ## Compile optimized binary
	cargo build --release --locked
release-check: check release-build ## Validate version, notes and artifacts
	python3 scripts/package.py "$(OUT)/release/yhteys" --check
release: release-check ## Prepare a local archive only
	python3 scripts/package.py "$(OUT)/release/yhteys"
bench: release-build ## Time 20 signed fixture verifications including process startup
	python3 scripts/bench.py "$(OUT)/release/yhteys"
clean: ## Clean default Cargo output only
	test -z "$(CARGO_TARGET_DIR)" && test ! -L target && test -f target/CACHEDIR.TAG
	cargo clean --target-dir target

SITE_PORT ?= 8175
.PHONY: site-build site-dev site-preview site-test
site-build: ## Generate the static website in dist/site
	python3 -B site/build.py
site-preview: site-build ## Serve the website on loopback
	python3 -B site/serve.py $(SITE_PORT)
site-dev: site-preview ## Alias for site-preview
site-test: site-build ## Check routes and capture responsive proofs
	node site/verify.cjs

PLACEVILLE_PYTHON ?= python3
.PHONY: demo-placeville
demo-placeville: build ## Verify two Placeville releases in a disposable Berth network
	"$(PLACEVILLE_PYTHON)" -B scripts/placeville.py "$(OUT)/debug/yhteys"

.PHONY: test-feed lighthouse demo-feed-live
test-feed: build ## Simulate interrupted and hostile feed syncs on loopback
	python3 -B scripts/test_feed.py "$(OUT)/debug/yhteys"
lighthouse: build ## Check both public flood bulletins offline
	python3 -B scripts/lighthouse.py "$(OUT)/debug/yhteys"
demo-feed-live: build ## Three publishers, one isolated reader and a gateway outage in Berth
	python3 -B scripts/feed_demo.py "$(OUT)/debug/yhteys"

.PHONY: demo-feed
demo-feed: build ## Three signed publishers on a simulated loopback gateway
	python3 -B scripts/feed_mock.py "$(OUT)/debug/yhteys"
