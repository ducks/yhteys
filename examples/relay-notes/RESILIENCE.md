# Can a new reader get Relay Notes after the publisher goes offline?

Run from examples/relay-notes in the Yhteys checkout.

    make resilience

This is an opt-in, private integration test. It requires the usual blog
build tools, Nix, Python 3.11+ with cryptography 40+ on the host, and Linux
with unprivileged user and network namespaces. The Yhteys flake supplies
Freenet 1.0.0, fdev 0.3.344, iproute2 and util-linux. The test uses Python's
cryptography package to export the bootstrap node's public X25519 key.
It never reads the private website signing key. fdev owns that key.

## Controls

The harness uses the same isolated network flags and public bootstrap
address format as the adjacent Berth implementation in src/freenet.rs.
Direct process control allows adding a completely new peer after a crash.
Only loopback exists in the namespace. Built-in network loading, telemetry
and updates are disabled. No web origin or external peers participate.
Node 2 is the bootstrap gateway so killing the publisher leaves a way in.

Every new peer starts with an empty data directory, its own HOME and
cache, and its own API port. Each reader gets only the website contract
address, publication token and public key pin in its config. Yhteys sync
checks the signature and the resource revisions. Separately, the harness
retrieves every staged file over that reader's gateway, including the
manifest, and compares the bytes with the publisher stage. This last check
matters because the signed v0 metadata does not cover the HTML body.

A crash sends SIGKILL, waits for exit and checks that the API is closed.
The harness discards the crashed node's temporary directory except when
restarting node 2. The comparison stage and signing keys stay in a separate
temporary directory. The harness edits only copies of the Markdown files.
All nodes and temporary state are removed at the end.

## Test sequence

1. Start nodes 2, 1 and 3. Publish through node 1 and allow five seconds
   for propagation without requesting the site from any reader.
2. Kill node 1. Start node 4 for the first time and verify the release.
3. Kill nodes 4, 3 and 2. Restart only node 2 using its saved data.
   Start a fresh node 5. It can obtain the website only from node 2.
4. Start node 6 and publish a changed summary and body with the original
   signing keys. Check the increased sequence, stable post ID and changed
   revision. Allow five seconds, kill node 6, and verify from new node 7.
5. Kill nodes 7, 5 and 2. Restart only node 2. Require new node 8 to
   retrieve the updated release at the original address.

## Example run, 2026-12-27 UTC

The private contract was 3L51URzUwdecvhRZSmUtZwrsR96ddCLJu1kR4XwYpJE5.
All four readers independently verified all seven files. Manifest SHA-256
values matched across the restart for each release.

| Sequence | Readers | Manifest SHA-256 |
| --- | --- | --- |
| 1 | 4 and 5 | fd6d5bde235937c15d0f8cf9153b2a564e753541a1c5a6537359e4734da9eeca |
| 2 | 7 and 8 | 6021948386133bef47d1d41f52f1fbbe1438778d8ec05ef3d65828cb6ec5c4b5 |

The address and signatures change each run. No permanent website is left
running. This tests short-term retrieval, signed updates and recovery of
node state after process crashes on one host. It cannot establish how many
peers will retain data, how long they retain it, survival of disk loss,
or availability across the public network. The reader already knows the
contract and publisher pin. Discovery is a separate question.

## Separate checks for retention and reachability

    make resilience RESILIENCE_FLAGS=--direct

After the first publication this kills nodes 1 and 3 before any reader
requests the site. A fresh Yhteys client then reads from the only surviving
node's own API. The test passed with all seven files matching. This proves
that node 2 had the site without a prior browser visit.

## Keeping the survivor online

    make resilience-continuous

Equivalent to `make resilience RESILIENCE_FLAGS=--continuous`. This skips
both restarts. The harness checks that the original node 2 process is
still alive after the last read. It starts every new node after the
first crash (4 through 8) with both --is-gateway and --gateway pointing
to node 2. That permits incoming connections on these new peers. They
start empty, use only loopback, and get no extra bootstrap addresses or
contract data. The Yhteys client still has to sync through the new
reader's own API. The readiness check still requires an active ring
connection. The existing 90-second join deadline for a lone survivor
is unchanged.

Observed with Freenet 1.0.0 on 2026-12-27 UTC, five consecutive runs
passed. In the first, node 2 reported two connections after the first
crashes and four after the second. Node 5 joined in about 0.2 seconds
and node 8 in about 0.3 seconds. Each retrieved the same seven files
as the corresponding earlier reader. The full test took 16.4 seconds.

| Sequence | Readers | Manifest SHA-256 |
| --- | --- | --- |
| 1 | 4 and 5 | d231a447bc1426f78a8684c279f6c3959c8c64803215529ac33c986750fa2758 |
| 2 | 7 and 8 | d669fec2623e6f49b19e363215239094691e514c5a8a96c8d1d5866639f4ef5d |

### Original topology control

    make resilience RESILIENCE_FLAGS=--ordinary

This retains the original continuous test with node 2 as the only
gateway. It can take 90 seconds and exit unsuccessfully at node 5.
The original gateway logged a transport handshake and a provisional
connection but the reader never reported an active ring connection.
The timeout preceded the manifest request. Allowing inbound connections
only on nodes 5 and 8 got node 5 through, but node 7 then timed out in
three trials. This is why the continuous test uses the role consistently
for all nodes joining after a crash.

This is a private network configuration fix. The upstream ordinary-peer
join behavior remains reproducible. The experiment does not establish
which internal routing decision caused the timeout or whether the same
behavior occurs on the public network.
