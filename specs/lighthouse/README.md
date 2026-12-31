# Lighthouse handoff

Synthetic fixture **placeville/flood-1**. A closes the east bridge.
B reopens it and withdraws news/detour.html. The public snapshots here were
retrieved by a separate Yhteys reader in a disposable Berth lab. No keys
or node storage are needed to check them. The lab is gone.

The fixed public test pin is
did:key:z6MkipR4mqhg6cjfctwWLCYNM5B9t3nXbjF8EHmW8FtG12TH
with publication placeville. The exact observed gateway destination was
/v1/contract/web/HVyNZKuYUcEjqAhuxwA37tkAW1RxUmQQxE6pRmTyybTi/news/flood.html
for both sequences. The contract is an address on that private network.
For production, establish both pin and destination independently.

From the Yhteys root run `make lighthouse`. With a built CLI on PATH,
copy this directory anywhere and run the following inside it.

```sh
set -e
pin=did:key:z6MkipR4mqhg6cjfctwWLCYNM5B9t3nXbjF8EHmW8FtG12TH
for version in a b; do
  yhteys verify-inventory "$version" --publisher "$pin" --publication placeville
done
```

Expect content-verified at sequences 1 and 2. Compare the revision,
content_sha256 (canonical inventory file map) and per-entry sha256 with
observed.json. This offline command checks one snapshot at a time. Persist
a trusted sequence and digest across reads to detect replay or forks.
Keep the exact bytes of the two JSON files and static bodies. No publisher
source tree, config or sibling repository is required.

majakka-a.json and majakka-b.json are optional Majakka v1 discovery records.
Treat their outer fields as untrusted hints. Compare title and path with
the signed entry and publisher with the trusted pin. The listing selects
a contract. Neither Yhteys signature attests that choice. Fetch
inventory.json and yhteys.json at the pinned root plus the listed bodies
to verify content. A copied listing alone carries metadata only.

A transport-only consumer should report which files or fields arrived,
their sizes and SHA-256 values, and mark independent verification unrun.
Do not claim a verified page from a matching address or a copied digest.
No downstream Lighthouse or Majakka execution was performed here.
