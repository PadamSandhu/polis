# Architecture

POLIS is five library crates and one CLI. They stack bottom-up, and the three
leaves (`did`, `secrets` and `telemetry`) depend on nothing else in the
workspace.

```mermaid
graph BT
  did["agntcy-polis-did<br/>did:key, JWKS"]
  secrets["agntcy-polis-secrets<br/>keychain storage"]
  identity["agntcy-polis-identity<br/>derivation, trust policy"]
  credential["agntcy-polis-credential<br/>SD-JWT VC vault"]
  telemetry["agntcy-polis-telemetry<br/>OpenTelemetry"]
  cli["polisctl"]

  identity --> did
  credential --> identity
  credential --> secrets
  cli --> identity
  cli --> credential
  cli --> secrets
```

## The crates

### `agntcy-polis-did`

An Ed25519 identity, its `did:key` encoding, agent key derivation, and the
JWKS derived from a set of DIDs. A leaf: no workspace dependencies and no
transport. Anything that needs to name an agent can take this crate alone.
`agntcy-polis-identity` re-exports these types.

### `agntcy-polis-identity`

Trust, and the readers for human key material. It reads OpenPGP and SSH keys,
and carries the policy layer: bindings, grants, trust anchors, proof freshness
and verifiable presentations.

The derivation itself lives in `agntcy-polis-did` and is re-exported here. It
is HKDF-SHA256 with salt `shadi-agent-derive`, the human's secret key material
as input, and the agent name as info — producing the 32-byte Ed25519 seed that
becomes the agent's `did:key`. The salt keeps its pre-split name, because
changing it would change every DID.

### `agntcy-polis-credential`

An SD-JWT VC holder and verifier, a DCQL query engine, release policy, and the
credential vault. Depends on `polis_identity` to bind a credential to the
agent that holds it, and on `polis_secrets` to store it.

### `agntcy-polis-secrets`

Keychain-backed secret storage with access verification. Platform backends
live under `crates/polis_secrets/src/platform`. A leaf, so a consumer that
wants only a secret store can take it without the identity stack.

### `agntcy-polis-telemetry`

OpenTelemetry initialisation and tracing sinks for polis runtimes and tools.
A leaf. See [Telemetry](telemetry.md).

### `polisctl`

The CLI over the above, published as `agntcy-polis-cli`. See the
[CLI Reference](cli.md).

## Separation from shadi and agentbridge

The trust decisions live here; the enforcement lives elsewhere. A SHADI
sandbox asks polis whether an identity may unlock a secret, and an AgentBridge
listener asks polis whether a presented credential admits a peer — but neither
mechanism is defined in this repository, and polis never calls back into them.

That is deliberate: a consumer may want a confinement technology other than
SHADI's, or a transport other than SLIM, without giving up the identity layer.

## Next steps

- [Security Notes](security.md) — the properties this design does and does not give.
- [Library Guide](api_integration.md) — using the crates directly.
