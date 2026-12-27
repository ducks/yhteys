# Prior art

Review on 2026-12-27 UTC. Web references below are mutable unless a revision
is listed. Project descriptions are upstream claims. Only native local
website publishing and retrieval were exercised here.

## Freenet

- https://freenet.org/build/manual/publish-a-website/ describes the existing
  signed website container, archive budget and sandbox. The fdev 0.3.344
  help and local v1.0.0 run confirmed init, list, publish, update, --key,
  --node-url and the gateway path. Both website operations offer
  --contract-wasm. See docs/freenet.md for source revision and evidence.
- https://freenet.org/build/manual/custom-domains/ describes optional proxy
  routing with a _freenet TXT record. DNS control can redirect visitors.
  Neither DNS nor an external gateway is required for a native peer.
- https://github.com/freenet/blog documents a working Hugo workflow. Its
  relative URLs survive the contract prefix. Its RSS links assume the
  default gateway port and sandboxed pages complicate autodiscovery.
  It checks pinned WASM and public parameters against a contract ID.
  Yhteys instead pins the fdev build and checks the derived website ID.
- https://github.com/freenet/delta describes an existing in-browser editor,
  shared site contract and private signing delegate. Yhteys consumes
  finished static files and leaves authoring to other tools.
- https://github.com/freenet/atlas reports a live early discovery UI and
  index. Its README discusses contract re-keying and signed registry
  resolution. https://github.com/freenet/atlas/blob/main/PROPOSAL.md is
  explicitly exploratory. Subjects, attributable descriptors, analyzer
  roles and collections are useful comparisons. We assume no deployed
  general-purpose descriptor schema or stable publishing API.

## Other publishing models

- https://docs.distributed.press/overview/ describes multi-protocol static
  publishing including IPFS content identifiers and mutable IPNS updates.
- https://standard.site/docs/introduction defines AT Protocol publication,
  document and subscription lexicons. We share the distinction between a
  work and the act of following it.
- https://github.com/nostr-protocol/nips/blob/master/5A.md specifies signed
  root and named site events mapping paths to file hashes. This is a protocol
  proposal/reference. Yhteys hashes logical metadata independently of files.
- https://federated.wiki/ has an independent neighborhood model. The front
  page was unavailable to the reader. https://github.com/fedwiki/wiki
  documents explicit neighborhood seeds and server/client modules.
- https://indieweb.org/POSSE was unavailable directly. The opposite pattern
  at https://indieweb.org/pesos explains publishing on one's own site before
  syndication. Yhteys retains publisher attribution across copies.
- https://intertwingly.net/code/venus/docs/index.html documents the Planet
  Venus feed aggregation and template pipeline, a precedent for static
  reading views.
- https://github.com/importantimport/hatsu bridges static sites to ActivityPub.
  Social delivery and interactions are outside this preview.

## Local interfaces inspected

Local checkout HEADs at inspection, with possible working-tree differences:

- Berth 0fcc73cedd38d845879eb35524eee7d312b8d491 documents berth up and
  berth exec for private peer networks. Its flake supplied the release hashes
  and nixpkgs pin used here. The optional make demo-peers test uses Berth
  20261226.4.0 to publish and retrieve through three private nodes. The
  single-node acceptance test needs only upstream tools.
- Tributary e33d1ee04464432ce213061d1d72df86da011aa7 is a River terminal
  client. No general web-feed discovery API was established. Evaluate a
  deliberate reading-list export only if the project exposes one.
- Raft 5a60466e10d0b09bb20f6e7427ea9b495ebf5185 indexes notes, projects
  and history and offers JSON queries. network.json could supply an importer
  with publication nodes and provenance. No existing importer is assumed.

The hypothesis tested here is that native Freenet and HTTPS can share a small
verified build input while sites keep their own publishing workflows.
