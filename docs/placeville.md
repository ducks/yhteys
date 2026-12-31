# Placeville from an existing build

## Clean start

From the repository root, use the README Rust toolchain, Python 3.11+
and Make. This first exercise is offline. The contract in the example
config is a placeholder. The temporary directory holds a **copy** of
both public builds and a new private key outside them.

```sh
make build
(
  set -eu
  cli="${CARGO_TARGET_DIR:-$PWD/target}/debug/yhteys"
  work=$(mktemp -d)
  trap 'rm -rf -- "$work"' EXIT
  cp -R examples/placeville/. "$work/"
  cd "$work"
  "$cli" identity init
  "$cli" publish --target lab --dry-run
)
python3 -B scripts/test_delivery.py "${CARGO_TARGET_DIR:-target}/debug/yhteys"
```

Expect a did:key, a pending plan with four added files, and four passing
simulated tests. A dry run signs locally and creates a private stage.
It never invokes fdev. The preview compares static paths with the last
attempt for a tracked target, or the last execution for a legacy target.
It reports old and new SHA-256 hashes and lists the manifest digest
separately. A change to metadata alone also needs a transfer. The diff
is incremental planning only. fdev sends the whole website archive.

## Private integration

Use Linux with user and network namespaces, iproute2, Berth 20261227.0.0
with `fault crash`, Freenet 1.0.0, fdev 0.3.344 and Python with cryptography
40+ on PATH. The latter exports the disposable gateway's public transport
key for a new peer, as in the Relay Notes resilience proof. The Yhteys
flake supplies Freenet and fdev. If using it, keep Berth on PATH and
select a host Python with cryptography via PLACEVILLE_PYTHON.

```sh
berth --version
freenet --version
fdev --version
make demo-placeville
```

Alternatively, with Berth and the Python package on the host:

```sh
nix develop --command make demo-placeville PLACEVILLE_PYTHON="$(command -v python3)"
```

The script starts three connected nodes in a temporary Berth project,
checks for loopback only, creates a website alias and replaces the
placeholder with the actual contract from fdev website list. Node 2 sends
A. Node 3 serves it. The follower has a separate working directory with only
its own config and cache. It receives the original DID, publication ID
and contract. The publisher independently asks node 3 for the manifest
and files using HTTP. No build directory is passed to the follower.
The processes share a host filesystem without a filesystem sandbox.

Expect verified sequence 1, a no-op repeat, then sequence 2 with only
news/market.html edited and news/map.html removed. The index and shared
CSS keep their hashes. The script prints a Majakka record, crashes node 2,
checks its API is closed and repeats the read on node 3. It then starts
node 4 with empty storage and inbound connections enabled, using node 1
as bootstrap. Join is bounded at 25 seconds and retrieval at 30 seconds
per reader. A failed read fails the proof. The script stops node 4,
runs berth down and removes the temporary project and keys on exit.
The deliberate node-2 SIGKILL diagnostic is expected.

## Running the adapter by hand

Only inside a private lab, configure a fresh target as in
[the example](../examples/placeville/yhteys.toml). Set gateway_port to
the sending API and reader_port to a different peer's API. Separate ports
are a configuration check. The operator must confirm they identify distinct
nodes and that the network is isolated. Loopback alone cannot establish
either property. Use the same private fdev HOME and alias throughout.

```sh
yhteys publish --target lab --dry-run
yhteys publish --target lab --execute
yhteys verify-delivery --target lab
yhteys publish --target lab --dry-run
# Change source from a to b, sequence from 1 to 2 and nine to ten in the abstract.
yhteys publish --target lab --dry-run --update
yhteys publish --target lab --execute --update
yhteys verify-delivery --target lab
```

Setting reader_port opts into tracking. Older configs still support
stage-only or fdev acceptance receipts. Use a fresh target name when
switching modes. Advance sequence even for a body-only change. An unchanged
native execution reports transfer none and skips fdev. Keep .yhteys private
and backed up alongside the separate fdev key store. Never serve these
directories. The CLI locks the workspace and atomically replaces per-target
state in .yhteys/delivery before sending. Acknowledgement marks the pending
bundle submitted. Only a matching read promotes it to verified. The reader
refreshes the gateway root, checks the exact signed manifest against the
original origin, hashes every expected asset, requires HTTP 404 for removed
paths and checks the manifest again. Each GET has an eight-second timeout
and file reads have a 1 MiB cap. This cannot enumerate unknown extra paths
or guarantee an atomic view across requests.

After a restart, timeout or missing acknowledgement, run verify-delivery
first. It needs the saved state and config, with no stage or source reads.
If unavailable or stale, retry verification later. Previous receipts and the
verified pointer remain. An outstanding attempt blocks a new sequence.
If the send is unconfirmed and inspection establishes that it needs
resubmission, repeat the original execute command with --retry and the
same inputs and sending port. An acknowledged send waits for verification.
There is no automatic retry or exactly-once delivery guarantee.
Keep .yhteys/receipts as evidence only. Old versions may disappear.

## A private copy of Jake's blog

Build with the usual generator outside this workspace. In the offline
exercise, before identity init, copy a reviewed public-only subset from
the private build into a new directory named blog under the temporary
workspace. Change source to blog, replace the publication and resource
metadata, and point each path at an existing HTML page. Keep index.html
and all referenced local assets. Use only the dry run. If the theme needs
unsupported scripts, absolute links or feeds, prepare a minimal separate
export. Never edit the live site or generator output. The adapter rejects
hidden paths, traversal, links to the filesystem, unsupported extensions,
suspicious credential names and common secret markers. These heuristics
can miss secrets or flag legitimate text. Review the staged files yourself.

## Identity and discovery

The website address depends on the fdev website public key and website
WASM. Both stayed fixed in this test. Changing either requires reviewing a
new contract pin. The Yhteys publisher is a separate Ed25519 key. Its
fingerprint below is SHA-256 of the raw verifying key. In v0 the resource
revision hashes the domain prefix `yhteys/resource/v0\0` and canonical
payload JSON. Ed25519 signs `yhteys/release/v0\0` followed by canonical
release JSON, including origin, sequence, paths, revisions and payloads.
Each prefix ends in a single zero byte.

**v0 does not sign HTML, CSS, other asset bytes or the contract.** The
content digest hashes the compact sorted JSON map from relative static
paths to lowercase SHA-256 hex, excluding yhteys.json. The delivery check
compares with a trusted local expectation. An ordinary sync or a directory
listing cannot provide that assurance.

After verification, copy .yhteys/discovery/lab.json for local interchange.
[Majakka fixture v1](../examples/placeville/majakka-v1.json) captures B.
The record describes the first signed entry. Combine contract and path as
`/v1/contract/web/{contract}/{path}` at your own gateway. Treat the directory
as untrusted. Verify the embedded manifest against an independently pinned
DID and publication, compare path, publisher and title to signed fields,
check freshness against the last accepted sequence and independently
confirm the contract. The example address is disposable.

## Observed Berth run

Both reads used contract `6zbvMLapjR2UgmVrMPk7E44MMSJGpmhxyD14eCFa3ZFF`
and path `news/market.html`. The DID is in the fixture. Publisher fingerprint
was `1bb4c5e51a4e1829e25dfac732b620d73f6b670a94fa8a461c8335e81aa68cae`.

| Sequence | Execute to verified | Resource revision | Content digest |
| --- | --- | --- | --- |
| 1 | 1.507 s | `b652619e78ee8ac26eb5bd09238176802eb18ab91c59ceb90eb5f7f9c09ce797` | `0b8813a503ddde86f3192dd9617f6ccbb8b80f05011d4108e080558ec347a5d3` |
| 2 | 0.394 s | `c08289e325230089643ed3a4296602ae099d2d45ff5453d9ca9c56d717a1af3d` | `c5f4ef81aef5306187db33029853557703effea93b9d01e454d036620d98146b` |

Node 3 confirmed the 404 on B. After publisher shutdown the warm read
on node 3 passed. Fresh node 4 joined in about 0.6 s and verified B within
the retrieval deadline. These are single-host observations with other
peers still online. They establish no retention period. The failure tests
in scripts/test_delivery.py use a simulated gateway and fdev.
