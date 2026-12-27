# 001 — One explicit key per publisher

Accepted. did:key encodes an Ed25519 public key without a network resolver.
A website contract ID depends on code and website keys and would couple
identity to transport. A DNS name would exclude node-only publications.
A key change currently creates a new identity. A future rotation protocol
needs authenticated continuity and an independent loss-recovery policy.
Use separate Yhteys and website keys.
