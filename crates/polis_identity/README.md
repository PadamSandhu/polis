# polis_identity

Trust policy and identity readers for Ed25519 agents expressed as `did:key`.

The identity type, the `did:key` encoding, agent key derivation, PKCS#8 PEM
keys and JWKS all live in [`polis_did`](../polis_did). This crate re-exports
them and adds:

- Readers for human key material: OpenPGP (`openpgp` feature) and OpenSSH.
- Bindings, channel grants, trust anchors and proof freshness.
- DID proofs and the verifiable-presentation layer.
- `agent_identity_from_env`, which reads the identity from `POLIS_AUTH=did`
  with `POLIS_HUMAN_SEED` or `POLIS_AGENT_KEY`.

Only `did:key` with Ed25519 is supported, per the DID design note.
