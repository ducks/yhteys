.DEFAULT_GOAL := help
YHTEYS ?= ../..
BERTH ?= ../../../berth/target/release/berth
PORT ?= 8088
export CARGO_TARGET_DIR := $(CURDIR)/target
.PHONY: help build cli preview new-post publish-plan demo resilience resilience-continuous check
help:
	@echo "build  preview  new-post  publish-plan  demo  resilience  resilience-continuous  check"
build:
	cargo run --quiet --locked
cli:
	cargo build --quiet --locked --manifest-path "$(YHTEYS)/Cargo.toml" --bin yhteys
preview: build
	python3 preview.py $(PORT)
new-post:
	python3 new_post.py
publish-plan: build cli
	cd build && (test -f .yhteys/publisher.key || ../target/debug/yhteys identity init)
	cd build && ../target/debug/yhteys publish --target preview --dry-run
demo: build cli
	nix --extra-experimental-features 'nix-command flakes' develop "$(YHTEYS)" --command python3 demo.py "$(abspath $(BERTH))"
resilience-continuous: RESILIENCE_FLAGS := --continuous
resilience-continuous: resilience
resilience: build cli
	nix --extra-experimental-features 'nix-command flakes' develop "$(YHTEYS)" --command unshare -Urn "$(shell command -v python3)" resilience.py $(RESILIENCE_FLAGS)
check: build cli
	cargo fmt --all -- --check
	cargo clippy --all-targets --locked -- -D warnings
	cargo test --locked
	python3 test_blog.py
