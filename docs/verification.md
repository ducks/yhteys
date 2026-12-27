# Local verification, 2026-12-27 UTC

Host x86-64 Linux. Cargo and rustc 1.100.1, Clippy 0.1.100, Python
3.14.10 and OpenSSL 4.1.0. An external CARGO_TARGET_DIR on tmpfs kept
build output off the nearly full workspace disk.

| Gate | Observation |
|---|---|
| cargo fmt --all -- --check | Passed |
| cargo clippy --workspace --all-targets -- -D warnings | Passed without exceptions |
| cargo test --workspace | 17 passed |
| cargo +1.99.0 test --workspace --locked | 17 passed at MSRV |
| make check | Passed, including Python escaping, mock redirect and offline tests plus mock gateway demo |
| make demo-freenet | Passed with a local node and independent loopback TLS server, see docs/freenet.md |
| make demo-peers | Passed with three private peers using Berth 20261226.4.0. Verified the update on a separate reader and stopped the lab before offline builds |
| Nix 2.24.9 | Offline package build and binary version passed. Fresh source copy and target directory passed nix develop --command make demo-freenet |
| Docker 29.9.3 | Multi-stage build with local base images and Cargo-vendored inputs, network disabled. Container --version passed |
| Local packaging | Original make release archive verified. After the peer changes, reran make release-check and verified a separate tar under dist/peers-preview with the original archive preserved |
| make bench | 20 successful signed fixture verifications including process startup in about 0.066 seconds on this host |

All 261 registry archive SHA-256 values matched Cargo.lock. Inspected
Cargo license metadata for the Linux dependency graph. No private key
files found in project source. No current vulnerability scan was available
locally. cargo-audit, cargo-deny and a local advisory database were absent.

These checks ran before Git initialization and covered local Linux builds only.
No public Freenet publication, remote deployment or binary release was performed.
