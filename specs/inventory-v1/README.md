# Detached inventory v1

A publisher serves two files at the root of the same pinned site.
The original yhteys.json is a signed v0 manifest (see specs/v0).
The new inventory.json has exactly two members, inventory and signature.
See specs/lighthouse/a and specs/lighthouse/b for complete vectors.

The inventory object contains exactly these members.

| Member | Meaning |
| --- | --- |
| version | Integer 1 |
| origin | Exact v0 publisher DID and publication token |
| sequence | Same positive safe integer as the v0 release |
| manifest_sha256 | SHA-256 of the complete canonical yhteys.json, signature included |
| files | Map from relative path to SHA-256 of the exact file body |

Both envelopes use compact UTF-8 JSON with recursively sorted ASCII member
names, no BOM, whitespace outside strings or trailing newline. Use ordinary
JSON short escapes for quote, backslash, backspace, tab, LF, FF and CR.
Encode remaining U+0000 through U+001F as lowercase four-digit Unicode
escapes. Leave other characters including slash and non-ASCII text literal,
without Unicode normalization. Preserve array order. Re-encode and compare
with the input bytes to reject duplicate members and alternate encodings.
Digests and signatures are lowercase hex. The signature is Ed25519 over
the ASCII bytes of `yhteys/inventory/v1`, one zero byte, then canonical
JSON of the inventory object alone. Verify strictly with the out-of-band
v0 origin pin. Verify the v0 signature and all resource revisions too.
The manifest hash binds the complete list of metadata revisions and paths.
The content digest reported by Yhteys hashes the canonical files map.
An entry's asset digest hashes only the bytes at its signed path.

Each inventory is a complete snapshot. Require index.html and every v0
entry path. Publish all static files from the reviewed build. The two JSON
envelopes, directory entries, private state, receipts and discovery records
are excluded. No recursive hash is needed. The reader considers only listed
paths active. An omitted old path is deleted even if a gateway or private
cache retains a copy. This does not prove remote erasure or the absence of
unlisted files. A later HTTP response to a browser can differ.

Paths are case-sensitive and already normalized. Reject instead of rewriting.
Use 1–32 nonempty slash-separated segments, at most 240 ASCII bytes total,
letters, digits, underscore, hyphen and dots, no segment beginning with a dot.
No absolute paths, percent encoding, query, fragment or backslash. Extensions
are lowercase html, css, jpg, png, gif, webp or ico. Limit files to 1024,
each body including each envelope to 1 MiB, and summed static bytes to
45,000,000. The sender also enforces the configured staging budget including
overhead. Remote HTML stays opaque. The inventory does not attest safety,
truth, availability, wall-clock freshness or the transport address.

| Publisher | Reader policy | Result |
| --- | --- | --- |
| v0 alone | Existing sync and collections, or explicit feed metadata mode | metadata-only |
| v0 plus v1 | Legacy reader | v0 metadata-only, sidecar ignored |
| v0 plus v1 | Default feed follow | content-verified after every covered hash matches |
| Missing, invalid or unknown inventory | Default feed follow | Reject candidate, retain prior head stale or mark unavailable |

For a given pinned origin advance sequence on any byte or metadata change.
A lower sequence is replay. A different signed pair at an observed sequence
blocks that sequence until a higher signed release arrives. Preserve the
high-water state even when downloading bodies fails. No implicit v0 fallback.
