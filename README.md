# Yhteys

**Independent by design. Connected by choice.**

Yhteys (Finnish for connection or contact) lets independent sites share signed
metadata at build time. Each publisher keeps its own generated HTML, theme,
repository and deployment process. An aggregator can show one art object with
two locations next to a research note that exists only on Freenet.

This local preview supports native signed v0 manifests. It has no runtime
service, crawler, unsigned feed importer or automatic deployment.

## Independently verify a publication feed

Run `make demo-feed` for three synthetic publishers and a fourth static
site using a simulated loopback gateway. Run `make lighthouse` to verify
both public flood snapshots offline. The opt-in `make demo-feed-live`
uses private Berth nodes and a sandboxed reader. See docs/feed.md for the
walkthrough and specs/lighthouse/README.md for the portable handoff.

Set inventory = true under [publication] to sign the static file map
alongside v0 metadata. Use `yhteys feed follow NAME`, `yhteys feed sync`
and `yhteys feed build --offline` for content verification. The original
v0 sync and collection commands verify metadata only.

## Run the proof

On x86-64 Linux with flakes enabled, from this directory:

```sh
nix develop
make setup
make demo
make demo-freenet
```

Alternatively use Rust 1.99+ with Clippy and rustfmt, a C toolchain, Make,
Python 3.11+ and OpenSSL 3+. Only the last command needs freenet 1.0.0,
fdev 0.3.344, iproute2, util-linux and unprivileged user/network namespaces.
The flake pins both upstream tools. The basic demo uses genuine loopback TLS
and a **mock** Freenet gateway. The live demo runs an isolated local node,
turns HTTPS off, resolves through Freenet, checks an update and rollback,
then disables loopback for two clean offline builds.

For a three-peer test, add Berth 20261226.4.0 to PATH and run
`make demo-peers`. Two Freenet nodes accept the publications. A third
node serves both to the aggregator. Berth stops before the offline builds.
See docs/freenet.md for reproduction and observed results.

Open the printed aggregator/index.html. Both servers stop before exit, so the
temporary HTTPS link will no longer respond. Each run creates a private
temporary directory with disposable keys, stages, receipts and outputs.
Remove that specific directory after inspection. Never deploy demo state.
If disk space is tight set CARGO_TARGET_DIR to an absolute build directory
on another volume before running Make.

## Try the Relay Notes blog

[Relay Notes](examples/relay-notes/README.md) builds a blog from Markdown
and uses Yhteys to sign and sync it. Run these commands from the repository root.

```sh
make -C examples/relay-notes check
make -C examples/relay-notes preview
```

Open http://127.0.0.1:8088/ to read the blog. The optional
[private Freenet test](examples/relay-notes/RESILIENCE.md) checks whether
a new reader can fetch each signed release after the publisher goes offline.

## Verify a Placeville update

The [Placeville walkthrough](docs/placeville.md) covers offline directory
diffs, opt-in delivery tracking with reader_port, recovery and a portable
Majakka record. Run `make demo-placeville` with the listed private lab
tools to publish two revisions and test a fresh reader after shutdown.
The signed v0 manifest authenticates metadata. The separate delivery
check compares asset bytes with the publisher's local hashes.

## Publish a static directory

Run make build and put the resulting debug binary on PATH. In an empty
working directory, run the following commands:

```sh
yhteys init
yhteys identity init
yhteys config check
yhteys doctor
```

Init creates a starter yhteys.toml and refuses to overwrite it. Identity init
prints a public did:key. Back up .yhteys/publisher.key privately. Ignore
.yhteys/ in your own repository and exclude it from deployments. Replace the
sample metadata and populate site/ with your generated index.html and assets.
A shortened example of the config structure follows.

```toml
version = 0
[[targets]]
name = "web"

[publication]
id = "a17"
name = "Kiln Index"
sequence = 1
source = "site"
budget = 500000

[[publication.resources]]
path = "index.html"
[publication.resources.payload]
id = "o93"
title = "Low tide"
abstract_text = "An iron slip bowl with a narrow band of exposed clay."
published_at = "2026-04-12T12:00:00Z"
kind = "object"
related_to = []
```

```sh
yhteys manifest build
yhteys manifest verify .yhteys/yhteys.json --publisher "$DID" --publication a17
yhteys publish --target web --dry-run
yhteys publish --target web --execute
```

Set DID to the independently trusted public identifier. The revision hashes
the canonical payload, including the abstract and relationships. Changing
HTML, theme, paths or hosting alone leaves it unchanged. Edit the payload to
record an editorial change. Advance sequence for every changed release.
Even dry runs sign and persist the local manifest and prepare a fresh tree.
Only execute writes a receipt and can invoke fdev on a Freenet target.
Web execution stages files for your own HTTPS deployer. Serve only the
reported stage directory at the site's root, including /yhteys.json.
The source tree stays untouched. Publication is independent per target.

For Hugo, Jekyll, Zola, Eleventy or handwritten sites, start with a small
generated subset. Use relative links to explicit filenames and local CSS.
This preview rejects scripts, forms, embedded content, CSS imports and URL
references, absolute links, symlinks, hardlinks and unsupported files. It
accepts HTML, CSS, PNG, JPG, WebP, GIF and ICO. See docs/threat-model.md.
If your theme needs more, create a separate minimal export for the demo.

## Follow publications

Use a different directory with its own yhteys.toml. Start from
examples/aggregator/yhteys.toml, replacing every test key and contract.
A web peer can be added before the collections table as follows. Replace
the illustrative host, public IPv4 pin and DID with independently obtained
values. Add the peer name to sources.

```toml
[[peers]]
name = "web"
origin = { publisher = "did:key:z6MkpNvzEQ4NPcE9UuzzumntrxSQGAXyKoVNr6g9DDmDQu3b", publication = "a17" }
endpoint = { transport = "https", host = "art.example.test", port = 443, ip = "93.184.216.34" }
```

```sh
yhteys config check
yhteys sync
yhteys resolve "$DID" a17 o93
yhteys collections build --offline
yhteys collections build --offline --locked
```

Sync refreshes all pinned peers. Resolve also refreshes, then returns the
first matching current location in configuration order. Transport failures
go to stderr. Sync exits 1 for partial results while retaining verified data.
An offline build requires a verified observation from the last sync for each
selected publication. Add --allow-stale to allow earlier observations of
the same highest release. Conflicting signed releases at the same sequence
block that publication across syncs, even with --allow-stale. A higher
unambiguous signed release clears the block. Freshness is relative to sync, with no timer.
Use --locked to require the previous dist-data/lock.json to match. Keep
a trusted copy of the cache and lock together for reproducible builds.

Copy dist-data/collections/everything.json into your generator's data
directory or run examples/aggregator/render.py from the aggregator directory.
It escapes text and displays Freenet contract/path pairs without inventing
web origins. The resulting HTML works from disk. Only explicitly authored
resources enter a new manifest. Ordinary feeds, if added later, will need
separate unsigned provenance.

## Development and release

- make help lists commands. make check runs lint, Rust tests, the adapter test
  and the mock demo. make bench times fixture verification plus CLI startup.
- nix build produces the CLI. Docker BuildKit users can run
  `docker build -t yhteys:local .` and
  `docker run --rm --network none yhteys:local --version`.
  The non-root image contains the CLI without Freenet. Bind a writable /work
  owned by UID 65534 for offline use. The image tags are mutable.
- make release-build compiles an optimized binary. make release runs the gates
  and prepares an x86-64 Linux tar and SHA-256 in dist/ without overwriting
  an existing version. Use a clean source revision, verify the checksum and
  extracted binary and review CHANGELOG.md before any separately approved
  release. UTC DateVer is YYYYMMDD.0.N. Package metadata is normalized.
  Compiler, system libc and source paths can still affect binary bytes.
  CI has read-only permissions and never publishes. Restore a prior CLI
  archive to revert the tool. Correct content with a higher sequence.

If sync fails, verify pins, HTTPS address, certificate and node port.
A stale gateway may need a root refresh. Check docs/freenet.md before
retrying a failed submission. A lock mismatch means inputs changed.
Inspect the differences before rebuilding without --locked. Do not delete
the cache to suppress rollback errors.

Read specs/v0/README.md for the wire format, docs/architecture.md for data
flow, docs/prior-art.md for comparisons and docs/threat-model.md for trust
and limits. This project uses the MIT license.

## Project website

Run `make site-preview` and open http://127.0.0.1:8175/ to review the
static site. See site/README.md for build and browser checks.

## Next

Future work could evaluate Tributary or Atlas interfaces and extend resource types,
links and key rotation. A native generator or social protocols would need
evidence from actual use. A useful first trial is a private copy of one
Gnarly Void object and an offline activity card for a local copy of Jake's
personal site, after confirming rights and selecting the material.
