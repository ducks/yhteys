# Architecture

One Cargo package separates the pure signed data model in src/lib.rs from
the CLI. src/config.rs validates local TOML. src/publish.rs signs only
authored resources, checks the source and copies to an isolated stage.
The HTTPS capability ends at staging. The Freenet capability additionally
runs fdev on explicit execution. Website keys stay under fdev control.

src/transport.rs implements Fetch for the validated peer configuration.
Only sync and resolve construct clients. src/snapshot.rs accepts a Fetch
implementation and clock for refresh. It groups verified releases by
publisher and publication and records observations separately by peer
config digest. A changed endpoint needs a new observation. Resolution checks
the full reference. A mirror that hasn't observed the new release supplies
no locations for it. No source can expand the configured peer set.

Each command takes an exclusive advisory file lock before touching private
state. Network waits serialize concurrent writers. Cache reads recheck
signatures and the origin index. The complete cache replaces one file via
a synced same-directory temporary file and rename. A single writer also
materializes output files individually, committing the lock last. Readers
requiring a coherent multi-file view should check the hashes or consume
after success. No transaction spans origins or external deployments.

Offline rendering has no fetcher or clock. The Python adapter consumes
the collection file without a server. Private state, generated collection
data, staged files and deployment receipts have separate directories.
See specs/v0/README.md for the interchange contract and docs/decisions/.
