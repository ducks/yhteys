# Native websites

## Isolated acceptance run

From the project root on x86-64 Linux with user namespaces and flakes:

```sh
nix develop --command make demo-freenet
```

Make builds the CLI first and runs the demo under unshare -Urn. A fresh
user and network namespace starts with only loopback. The harness checks
the interface list, brings loopback up, uses temporary HOME and XDG dirs,
starts `freenet local` and waits for port 7509. This is a real single
local-mode Freenet node. No other peers, public bootstrap, public gateway,
DNS or preexisting website keys are involved. This exercises native contract
handling and the HTTP gateway, without testing replication or propagation.
If unshare fails, enable user namespaces in a suitable Linux test VM.
Do not substitute a public node.

The pinned release binaries are from freenet-core v1.0.0. The CLI uses
the built-in website WASM. Website identity depends on both WASM and
the fdev public key. Pin the binary and contract together. Run
`fdev website init test-art` only inside a disposable environment for
testing. Get the public address with `fdev website list`. Store the
alias and that address in the publishing config, with gateway_port at
the top level above all tables. For example, inside that environment:

```toml
gateway_port = 7509
# ... publication and resources ...
[[targets]]
name = "native"
key = "test-art"
contract = "5UgGXB177o6Q2XdCNNRwBst8anFiZsJGdBcs8QPqBtoL"
```

That address is a disposable test observation. Replace it with the value
from your isolated node's setup. A peer uses transport = "freenet" and
contract inside endpoint plus the Yhteys origin pin, as in
examples/aggregator/yhteys.toml. No HTTPS config is needed.

Review `yhteys publish --target native --dry-run`. Execution checks
the alias/address pairing before submission and looks for the expected
address in the successful fdev response. It invokes this command shape:

```sh
fdev --node-url 'ws://127.0.0.1:7509/v1/contract/command?encodingProtocol=native' website publish STAGE --key ALIAS --timeout 30
```

For later releases use the Yhteys --update flag, which selects website
update. Both operations require --execute. Review the node's topology first.
A loopback API can belong to a public network peer. Public publication
requires separate approval. The demo is the supported isolated test.
An accepted response records a receipt in .yhteys/receipts. A timeout or
unconfirmed contract can still mean a remote change. Inspect the gateway
and compare the signed sequence and digest before retrying. There is no
distributed transaction or auto-retry.

The gateway path is /v1/contract/web/CONTRACT/yhteys.json. GET the root
ending in / first. During probing a direct JSON GET after update returned
v1 even after two seconds. A root GET refreshed extraction and the next GET
returned v2. Every Freenet fetch therefore performs both requests. See the
web_home and cache handling in crates/core/src/server/path_handlers.rs,
also inspected locally in freenet 0.1.188 at
0c8e413957a7d42039f165cf46f2f5c6b20a0c9b. Binary validation used 1.0.0.

The upstream manual at https://freenet.org/build/manual/publish-a-website/
describes a signed increasing container version, a full xz archive transfer,
a 50 MB node ceiling, 3 MB practical maximum and 500 KB target. These are
upstream figures, not measured throughput. The sandbox restricts external
loads. Root-relative paths lose the contract prefix. Use relative assets.
Yhteys enforces the configured uncompressed byte budget including manifest
and a 512-byte allowance per entry, capped at 45,000,000. This is a preflight
estimate. Keep the index and manifest small enough for the 1 MiB GET limit.
For art, export thumbnails and keep large originals outside the bundle.

## Recorded local evidence

Run on 2026-12-27 UTC with Freenet 1.0.0 (7907b3fce619), fdev 0.3.344,
Rust 1.100.1, OpenSSL 4.1.0 and Python 3.14.10. These are public identifiers
of disposable fixtures. No keys are needed to reproduce with new identities.

- Art contract 5UgGXB177o6Q2XdCNNRwBst8anFiZsJGdBcs8QPqBtoL
- Research contract AFQyeJH32mz3LBGjw4Zzn9twrhAfBSm9nHGS2zTBhv3G
- Art sequence 1 revision 66f826e5613a5817abc4798471a2b56ea19c86bb7e6db64aa8d13ac863290166
- Art sequence 2 revision 705388addf3810baf98bc7f742d5667f720e1023c40e35c91fd050b713fe7f44
- Two publishers, three verified locations. HTML headings and CSS checked.
  HTTPS connection refused, fallback verified at sequence 1. Same contract
  updated and verified at 2. Reintroduced HTTPS sequence 1 rejected.
  Restored sequence 2 on HTTPS. Node stopped and loopback disabled.
- SHA-256 matched between two clean offline builds in that run.
  collections/everything.json 3da30b64875def2dffd40c9337ead79c3498d763475fe6ddae4e9a3cc73e23ff
  network.json cef1793b248ca0355f1ca87da22840f69fa8efbc56a1f731713bf611dde8b6cd
  lock.json 9506d2a34cf8d4180641f20bf250c0742a660f37d4004388a9d9b2ea244c712e

Fresh keys, contracts and ports change snapshot hashes across runs. Both
logical revision digests stay the same for the same example payloads.

## Three private peers

Use the same Linux prerequisites as the single-node test, plus a trusted
Berth CLI on PATH. The tested binary reported 20261226.4.0. Berth is optional
and is not bundled with the Yhteys flake. With the adjacent local build
available, run from the Yhteys root:

```sh
nix develop
export PATH="$PWD/../berth/target/release:$PATH"
berth --version
make demo-peers
```

scripts/peers.py creates a new temporary project using Berth's schema 1
network configuration with three nodes. It calls berth up --network-only,
reads the node API ports and connectivity from berth ps --json, then uses
berth exec --node node-3 to run inside the private namespace. Only loopback
is present. No host forwarding, app build or existing lab is needed.
The art publisher sends fdev commands to node-1 and the research publisher
to node-2. Only node-3 serves Freenet reads. The clients share one Linux
network namespace and use separate Freenet node processes and API ports.
This tests cross-peer delivery on one host, without measuring durability
after node loss or public network propagation.

The Berth shell exports WS_API_PORT for its default node. fdev interprets
that as a --port argument, conflicting with --node-url. Yhteys clears both
WS_API_PORT and FREENET_NODE_URL in the fdev subprocess and selects the
configured port explicitly. A CLI test covers both inherited variables.

The launcher runs berth down on exit from the online phase. A new network
namespace with loopback down runs both clean builds and checks the lock.
The printed private working directory retains online-snapshot,
first-offline-snapshot and dist-data under aggregator for comparison.
It also contains disposable keys. Keep it private and remove it after review.

Observed 2026-12-27 UTC on Freenet 1.0.0 with fdev 0.3.344:

- node-1 on 7501 accepted the art site at
  9Jjo6N4Nj6XbLa1cDgpEXmMLWocko38jaFmEbSr5UDK8.
- node-2 on 7502 accepted research at
  qBpsrHbt2SrbbqQwdPqNjnKqYdLRK79TrxwraFdF5N4.
- node-3 on 7503 returned both sites. HTTPS stopped and resolution still
  returned the art revision. Node-3 served sequence 2 at the same contract.
  The aggregator rejected the stale HTTPS sequence 1 and accepted the
  updated web mirror. The final sync snapshot and both clean offline collection hashes matched
  b238e806e53b222f32d5a1feba95a162f9e4ea79fb57ac639eebfef94a874aa2.
