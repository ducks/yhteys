# Threat model

Assume hostile peer responses, stale or deceptive gateways and accidental
operator mistakes. Trust the local account, config, binaries, private state
and static source directory. Keep them free from concurrent untrusted edits.
File locking coordinates cooperating commands only. Do not run from shared
writable directories or use unreviewed generator output.

## Trust and replay

Verify a publisher DID and publication token out of band before following.
The key proves signing authority only. It cannot establish real-world
identity, license, editorial truth, safety or recency. HTTPS authenticates
delivery to a hostname. Freenet signs container state separately. Neither
replaces the Yhteys pin. The resolver never follows a peer-supplied URL.
An attacker controlling a pinned key can sign misleading text, omit entries
or exhaust the sequence. Freeze sync and re-establish trust manually after
compromise. There is no automatic rotation, revocation or recovery.

Protect cache.json, receipts, publisher.key and the snapshot lock. Cache
signatures are rechecked, but local observations and high-water history
depend on trusted storage. Deletion or restoring an old backup weakens
rollback detection. A previously unseen signed release may already be old.
Errors preserve the last accepted record. --allow-stale makes older evidence
eligible explicitly. The cache preserves the highest unresolved signed
conflict per origin. A disappearing mirror cannot resolve that conflict.
A lock is a consistency check, unsigned and mutable.

## Requests and data

Peer names and contracts are allowlisted. HTTPS requires a lowercase
hostname and explicit IPv4 connection pin. TLS still checks the hostname.
The resolver override prevents DNS re-resolution. Update the IP manually
when hosting changes. No environment proxies, automatic redirects, recursive
fetches or automatic retries. Block special/private IPv4 ranges including
link-local, private, carrier NAT, multicast, documentation and loopback.
Only explicit loopback = true permits HTTPS loopback. test_ca applies
only there. Freenet always needs an explicit gateway_port and uses literal
127.0.0.1. Never expose the node API externally. Apply egress filtering
for additional protection against local routing or malicious config.

HTTP status must be 200. Bound each request to 10 seconds and body to 1 MiB.
Freenet needs two sequential requests. Peer count is operator-controlled.
The local node may retrieve a much larger archive before responding.
Yhteys does no extraction or XML parsing. Keep the upstream node patched.
Website source preflight denies traversal, hidden entries, links, unsupported
assets, active HTML elements and risky URL attributes. CSS checks are
deliberately conservative, including rejection of comments and escapes.
Preflight is a compatibility check for trusted input, not an HTML sanitizer.
Use only audited source. Remote text goes through escaping in the adapter.
Render only verified, locally generated snapshots. Never treat metadata
as executable templates. No source HTML is incorporated into collections.

## Dependency review

The Linux Cargo metadata review found MIT/Apache and other permissive
licenses, Unicode-3.0 and CDLA-Permissive-2.0 data, plus MPL-2.0 for
cssparser, cssparser-macros, dtoa-short and selectors. Keep dependency
notices and make applicable source available before binary distribution.
The project license covers original work. Freenet and fdev are separate
programs. The local tar is for inspection only. Run a current RustSec audit
and review notices before distribution. Cargo.lock checksums do not detect
known vulnerabilities.

## Feed trust boundary

The v0 signature authenticates metadata only. Placeville's original
verify-delivery compares with publisher-local expectations. Inventory v1
adds a publisher signature over the complete asset map and v0 manifest
digest. The independent reader keeps its own pin and high-water history.
It verifies cached blobs before reuse and during builds. A directory can
misdirect readers, suppress an update or replay a valid old release to a
first-time reader. Protect the endpoint and key pins independently. No
publisher HTML is embedded in the fourth site. Never serve .yhteys or
raw blobs. Only verified inventory membership establishes which paths are
active. Old blobs may remain on disk. Allow disk space for staging, history
and unreferenced data. Requests have individual limits, without an overall
sync deadline or disk quota. See docs/feed.md for explicit manual recovery.
