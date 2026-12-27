# 002 — Whole releases and explicit peers

Accepted. Small signed manifests make stale mirrors and deletions observable
without a database or recursive discovery. Common relative paths simplify
cross-transport checking. A release update requires a higher sequence and
all metadata must fit the fetch limit. We defer path remapping and unsigned
feed import. Keep compatibility data in a separate provenance class if added.
