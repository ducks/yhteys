# Yhteys native v0

The manifest is a UTF-8 JSON object at site-root yhteys.json. This path
is a project convention. See schema/manifest.json and the test-only signed
examples in examples/. No private signing fixtures ship. Schema validation
is structural. Consumers also enforce key decoding, signature, revision,
unique resource IDs, UTC timestamps and the local origin pin.

## Model

An origin pairs publisher and publication. Publisher is did:key with the
Ed25519 public-key multicodec prefix (hex ed01) and 32 verifying-key bytes
in multibase base58btc (z). Reject weak keys. Publication and resource IDs
are case-sensitive opaque tokens of 1–64 ASCII letters, digits, hyphens or
underscores. Allocate once. A reference pairs origin with resource id.
Name, path, contract and title never participate in identity.

A release is a complete ordered list of entries for one origin, version 0,
a name and an integer sequence from 1 through 9007199254740991. Removing an
entry withdraws it from the next snapshot. Each entry binds a relative HTML
path, revision and payload. Segments contain ASCII token characters and
internal dots only, with no leading dot. Paths have at most 240 bytes.
Payload includes id, title, abstract_text, kind, published_at in UTC seconds
(YYYY-MM-DDTHH:MM:SSZ) and an ordered related_to array of references.
Relations are informational. Never traverse them for discovery.

## Canonical bytes

Reject unknown or duplicate members and unsupported versions before use.
Use RFC 8785 JSON Canonicalization Scheme on the typed model. This subset
has fixed ASCII property names, strings, arrays and safe positive integers
plus version zero. No floats, optional nulls or normalization. UTF-8,
lexicographically sorted keys, compact JSON, preserved array order. The
locked serde_json sorted map encoder covers this subset. Enabling its
preserve_order feature would break the canonical test.

- Revision is lowercase hex SHA-256 of ASCII `yhteys/resource/v0`, one zero
  byte and canonical payload. Art sample digest is
  66f826e5613a5817abc4798471a2b56ea19c86bb7e6db64aa8d13ac863290166.
- Signature is lowercase hex of 64 Ed25519 bytes over ASCII
  `yhteys/release/v0`, one zero byte and canonical release. Use strict
  verification. The release covers all entries, origin, revision claims,
  paths, sequence and name. It excludes the signature and deployment config.
- Manifest pins in the lock are plain SHA-256 of the canonical whole manifest
  including signature. Identity plus revision distinguishes mirrored resources.
  The revision alone cannot distinguish two publishers with the same payload.

Neither hash binds the HTML or the complete text of an article outside
the payload. A locator means that endpoint supplied this verified manifest
and its publisher signed the path. It does not attest current page bytes.
Mirrors in v0 must expose the same release including paths. Different HTML
wrappers may serve those paths. An unsigned location hint has no authority.

## Synchronization and interchange

Compare sequences across all mirrors of each origin. An identical release
can replay idempotently. Reject lower sequences and different releases at
a previously accepted sequence. If two verified releases disagree
at one sequence (including the cached head), persist the highest conflicting
sequence for this origin. Reject it and all earlier sequences even when
one mirror later disappears. Block resolution and offline use, including
--allow-stale, until a strictly higher uncontested release is verified.
Other origins continue syncing. Report partial failure.
Only observations that match the highest accepted manifest digest qualify.
First sync has no independent proof of recency. Trust the local cache or
restore from a trusted backup. New keys need new out-of-band pins.

dist-data/network.json contains version 0 and verified observations in peer
order. Each gives peer alias, origin, sequence, manifest_sha256 and endpoint.
A locator is either {transport:"https",url} or {transport:"freenet",contract,path}.
No local gateway or IP overrides are exported. An alias must be public-safe.
For Raft-style ingestion join origin to the corresponding collection rows.
Collections have version 0 and ordered items containing origin, name, payload,
revision, locations and display (first eligible configured peer). Sort by
published_at descending then publisher, publication and id ascending, truncate
to limit. Use the full reference for joins. This data is derived, unsigned
and never presented as a new publisher's native release.

lock.json contains version, peer manifest digests, collection definitions and
SHA-256 of canonical outputs by relative path excluding the lock itself.
--locked recomputes this object before writing. It checks intended output
against the existing lock and regenerates files, including missing ones.
Publish only files listed by the current lock. Older removed collection files
can remain on disk. Fetch times and last-sync status stay in private state.
