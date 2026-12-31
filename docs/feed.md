# Build a fourth site from three signed publishers

## Start clean

From the Yhteys root use Rust 1.99+, a C toolchain, Make and Python
3.11+. Rust dependencies are locked. The following uses temporary keys
and a **simulated** loopback gateway. It requires no node, sibling project,
private data or external service.

```sh
make build
make lighthouse
make test-feed
make demo-feed
```

Expect two verified flood snapshots, four failure and recovery tests,
three current publishers on A, then Placeville at sequence 2, Void current
and Moist stale. The mock shuts down before the second static build.
To inspect the fourth site, run this optional variant. Only the public
feed and page remain in the new directory until cleanup.

```sh
work=$(mktemp -d)
python3 -B scripts/feed_mock.py "${CARGO_TARGET_DIR:-target}/debug/yhteys" "$work/site"
cat "$work/site/feed.json"
# Open the generated index.html locally, then remove just this temporary directory.
rm -rf -- "$work"
```

The fixtures in examples/feed are original synthetic material. Jake's
Placeville journal uses the nested layout and shared stylesheet of the
earlier example. Gnarly Void contributes a print and Moist Research a
gauge reading. Both demos copy them into separate temporary roots with
separate signing keys, state and stage trees. The fourth root starts empty.

## Publisher

For a local stage, copy one example outside the checkout and sign it.

```sh
(
  set -eu
  cli="${CARGO_TARGET_DIR:-$PWD/target}/debug/yhteys"
  work=$(mktemp -d)
  trap 'rm -rf -- "$work"' EXIT
  cp -R examples/feed/placeville/. "$work/"
  cd "$work"
  "$cli" identity init
  "$cli" publish --target web --dry-run
)
```

Set inventory = true under [publication] for any compatible existing
build. Keep the key outside the public tree. Review the stage printed
in the plan. It includes every static asset, yhteys.json and inventory.json.
Only a publish operation creates the inventory. Increment sequence for
every changed release, including body-only edits. Even a dry run produces
signatures and records a local inventory checkpoint. Preserve .yhteys.
The private native workflow and explicit --execute gate are in docs/placeville.md.
The fdev website transfer remains a whole archive.

## Reader

Use the CLI on PATH. In a fresh directory create a version 0 yhteys.toml
with one or more peers, exactly as for sync. For example, the following
pins describe the retired Lighthouse lab. For a new private lab supply
its independently confirmed values. Never point a demo at a public node.

```toml
version = 0
gateway_port = 7501
[[peers]]
name = "journal"
origin = { publisher = "did:key:z6MkipR4mqhg6cjfctwWLCYNM5B9t3nXbjF8EHmW8FtG12TH", publication = "placeville" }
endpoint = { transport = "freenet", contract = "HVyNZKuYUcEjqAhuxwA37tkAW1RxUmQQxE6pRmTyybTi" }
```

```sh
yhteys feed follow journal
yhteys feed sync
yhteys feed build --offline
```

Follow is local and records the full configured peer. Repeat for each
source. Use --gateway-port PORT on follow to select a separate local
Freenet API. The default requires a signed inventory. For a v0-only
publication opt into --metadata-only on first follow. That mode never
claims content verification. Existing sync, resolve and collections
commands remain v0 metadata readers. See specs/inventory-v1/README.md.

Sync returns 1 on partial failure. Inspect stderr and the per-source JSON
lines, then build explicitly to show stale results. The reader marks
previous observations stale before any requests. It uses the existing
pinned transport, verifies both signatures and persists the signed sequence
and digest before retrieving assets. Per-file hashes are checked even for
cache hits. Verified blobs stage under .yhteys/blobs by digest. Only a
complete candidate can atomically replace its active entry in
.yhteys/feed.json. An interrupted operation may leave unreferenced blobs.
No automatic garbage collection runs. Protect the cache and high-water
state together. A new reader has no independent way to detect an old but
valid first observation.

On failure the last good entry remains visibly stale. A source with no
good entry appears unavailable. Re-run sync after interruption or outage.
A signed equal-sequence conflict requires a higher release. A broken local
blob fails offline verification. Restore trusted state or sync a good
snapshot before rebuilding. Never clear history to bypass a rollback.

Build emits dist-feed/index.html and dist-feed/feed.json in source-name
then resource-ID order. It rechecks stored signatures and assets, includes
no clock or host paths and never requests network data. Each file is
atomically replaced separately. Publish only a completed output directory.
The anchor hashes the full origin and resource token. The logical ID is
a readable publication/resource label and can collide across publishers.
Related references resolve to local anchors by full identity. Missing
targets produce no link or fetch. Signed plain text is escaped. Publisher
HTML, styles and private cache files are never copied into the fourth origin.
A later visit to the original site is outside this verification.

## Key transition and loss

Stop sync and back up state. Authenticate the new DID and destination
through an independent trusted channel. Keep the publication token, edit
the peer in yhteys.toml and explicitly approve the old pin being replaced.

```sh
yhteys feed follow journal --replace-key "$OLD_DID"
yhteys feed sync
yhteys feed build --offline
```

Repeat any gateway override or metadata-only option. An unapproved config
edit cannot move trust. Approval starts a new sequence history for the new
origin. The old verified head stays stale with its original DID and location
until replacement passes. Publisher-scoped anchors change. Update cross-site
references explicitly. For a lost key restore a trusted backup or create
a new private identity in a separate workspace and repeat the manual pin
ceremony. Freeze the feed if identity cannot be re-established. A directory
listing and an old signature alone cannot delegate trust.

## Private proof

On Linux enable user, mount, PID and network namespaces. Put Berth
20261227.0.0, Freenet 1.0.0, fdev 0.3.344, bubblewrap, util-linux and
iproute2 on PATH. The flake supplies the tools except Berth. The original
shutdown proof also needs Python cryptography 40+ per docs/placeville.md.

```sh
make demo-feed-live
make demo-placeville
```

scripts/feed_demo.py checks loopback-only networking. Node 2 sends
Placeville and Void, node 3 sends Moist. Each publisher has a separate
fdev HOME and website alias. The sandboxed reader sees system libraries,
the CLI and its own directory. It receives the public pins and endpoints.
Node 1 serves Placeville and Void. Node 3 serves Moist. Void references
the flood bulletin by the original DID. Only the bulletin changes. After
publisher-side readback on node 1 the harness crashes node 3 before the
second reader sync. The expected partial failure must leave Moist stale,
Void unchanged and B current. The test checks that the detour is absent
from B's active inventory. The publisher also requires HTTP 404.
After berth down the reader rebuilds under unshare -Urn with loopback down.
Both output hashes must match. Temporary labs and keys are discarded.
A fourth peer retaining Moist could still serve it at another endpoint.

See docs/verification.md for observed results and limitations. For the
portable public sample and exact destinations use specs/lighthouse/README.md.
Majakka is optional. To save a new pair of public vectors only, run
`python3 -B scripts/feed_demo.py target/debug/yhteys NEW_DIRECTORY`
with the same private prerequisites. Use a nonexistent output directory.
