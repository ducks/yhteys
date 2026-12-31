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

## Independent feed, 2026-12-31 UTC

Baseline at 9859d23 passed make check and make demo-placeville. The
original market example verified A in 1.805 s and B in 0.369 s. After
the changes another run verified both (2.052 s, 0.262 s) and passed
warm and empty-storage reads after the publisher stopped. That experiment
uses v0 and publisher-side comparisons. It shows short-term retrieval
while other peers survive on one host. It does not prove signed inventory
verification, long-term availability or survival of every peer's loss.

### Independent live read

make demo-feed-live used Berth 20261227.0.0, Freenet 1.0.0 and fdev
0.3.344. Three separate publisher homes used private lab nodes 2 and 3.
The fourth site's CLI ran under bubblewrap with no publisher directories.
Node 1 served the journal and studio. Node 3 served Moist and was killed
before the second sync. The reader reported partial failure, retained the
last verified Moist entry visibly stale and activated B. Void stayed current
and its link resolved to the journal's local anchor. The journal verified
through the original DID at
4LLUcZQiWoQRiMpTadcx6jNtZXbAGbWCuiL7Yo2DkQX1/news/flood.html.
The active inventory lost news/detour.html and publisher readback checked
HTTP 404. Observed byte counts below cover completed HTTP response bodies
at the reader API. They exclude headers, failed bodies, fdev submission,
publisher readback and peer-to-peer archive traffic.

| Sync | Asset fetched | Verified cache reuse | Signed envelopes | Gateway root refresh |
| --- | ---: | ---: | ---: | ---: |
| A, all three | 691 | 0 | 3624 | 528687 |
| B, journal | 211 | 168 | 1300 | 176228 |
| B, studio | 0 | 113 | 1193 | 176229 |
| B, Moist offline | 0 | 0 | 0 | 0 |

The refresh body is discarded. This gateway overhead dominates tiny sites.
Stale data retained without a successful refresh is excluded from reuse.
Both builds matched after Berth shutdown in a fresh network namespace.

- feed.json SHA-256 f38301d2a0c11da9ed7a0ca8e9b7c2adb9f785e273c1b641d0003802aae713db
- index.html SHA-256 bedaf33127bf5fb297e704ad2eb8edd7209c05e0e6808c30910f782b60b23110

Keys and contracts change per run. The committed public Lighthouse vectors
came from an earlier successful four-node run. The independently observed
resource revisions, individual page hashes and whole content digests in
specs/lighthouse/observed.json matched the three-node run. Only Yhteys
verified these data. No external directory or downstream reader was tested.

### Failure observations

In one four-node trial fdev could not confirm B after a peer was stopped
before submission. Another trial through node 3 still saw A at the
35-second readback deadline. The harness failed both trials. The final
three-node proof uses the bootstrap gateway and injects the outage after
submission and readback but before the separate feed sync. This isolates
reader failure handling. Propagation time remains variable.

make demo-feed simulates the gateway on loopback. make test-feed injects
corruption with unchanged signatures, kills a reader mid-transfer, checks
replay and a signed fork, rejects an unknown signer and unapproved rotation,
accepts a manually pinned replacement and exercises v0 escaping. Rust
tests cover unsafe signed paths, bounds, manifest binding and deterministic
signatures. make lighthouse checks both fixed snapshots without a node.
