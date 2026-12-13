# Library Guide

The `agntcy-polis-*` crates are usable directly, without `polisctl`. Most
integrations touch two of them: `polis_identity` to establish who an agent is,
and `polis_secrets` to gate what it may read.

## The shape of an integration

1. **Provision identities** — derive agent keys and DIDs from a human source.
2. **Verify a session** — validate a DID or verifiable-credential
   presentation, and record the outcome.
3. **Gate secret access** — release secrets only to a session that verified.

Step 1 is usually done once, ahead of time, with the CLI. Steps 2 and 3 are
what your process does at run time.

## Provisioning identities

```bash
polisctl derive-agent-identity --source ssh --in ~/.ssh/id_ed25519 \
  --name reviewer --out-dir ./identities
```

Without `--no-store`, the derived key is written to the secret store under
`--prefix` (default `agent_keys`), where `polis_secrets` can find it. See
[Getting Started](getting_started.md) for the full walkthrough and
[CLI Reference](cli.md) for every flag.

## Rust API

The integration surface lives in `polis_secrets`.

### Core traits and types

- `SecretStore` — storage backend (platform keychain by default).
- `AgentVerifier` — verifies a session before secret access, and each request
  before it is sent.
- `SessionContext` — session metadata the verifier judges.
- `RequestContext` — one request as `verify_request` sees it: a locally
  generated `evaluation_id`, the sender-chosen message id, the destination
  DID, and the message text only when the verifier's `wants_content` is true.
- `AgentSecretAccess` — the gatekeeper for per-session secret access.
- `SecretBytes` — zeroizing wrapper for secret material.

`AgentVerifier` has one required method:

```rust
fn verify(&self, session: &SessionContext) -> SecretResult<()>;
```

`verify_request` defaults to calling `verify`, so a verifier that only judges
the session keeps working unchanged. `wants_content` is `false` by default, so
message text is never copied into checks that do not read it.

### Verify, then access

```rust
use polis_secrets::{AgentSecretAccess, AgentVerifier, SecretError, SessionContext};

struct AllowVerifier;

impl AgentVerifier for AllowVerifier {
    fn verify(&self, session: &SessionContext) -> Result<(), SecretError> {
        if session.verified {
            Ok(())
        } else {
            Err(SecretError::NotAuthorized)
        }
    }
}

fn main() -> Result<(), SecretError> {
    let store = polis_secrets::default_store();
    let verifier = AllowVerifier;
    let access = AgentSecretAccess::new(store.as_ref(), &verifier);

    let mut session = SessionContext::new("agent-1", "session-1");
    session.verified = true;

    access.put_for_session(&session, "app/config", b"secret")?;
    let secret = access.get_for_session(&session, "app/config")?;
    let value = secret.expose(|bytes| bytes.to_vec());

    println!("secret len: {}", value.len());
    Ok(())
}
```

`SecretResult<T>` is an alias for `Result<T, SecretError>`, so either spelling
works in an impl.

### `SessionContext` fields

- `agent_id` — logical agent identifier
- `session_id` — per-session identifier
- `verified` — whether verification succeeded
- `claims` — DID/VC claims
- `did` — the session's agent DID, if identity verification set one
- `did_proven` — `true` only when a signature on the message proved `did`

Set `verified` only after validating a presentation. The example above trusts
the flag because it *is* the example; a real verifier is where the checking
happens. A flag set by the caller is not proof of identity. The crate ships two
verifiers: `NoopVerifier` always refuses, and `DidProofVerifier` accepts only a
session whose `did` was proven (`did_proven`), whatever `verified` says. Build
such a session with `SessionContext::with_proven_did`.

## Error handling

`SecretError` has five variants:

| Variant | Meaning |
| --- | --- |
| `NotSupported` | Operation not supported by the selected backend |
| `NotAuthorized` | Session verification failed |
| `InvalidInput` | Key does not exist, or malformed input |
| `StorageFailure` | Backend failure or OS error |
| `StoreNotFound` | No store exists yet — nothing has provisioned one |

## Telemetry

Add `agntcy-polis-telemetry` and call `init` once per process, `shutdown` on
the way out. See [Telemetry](telemetry.md).

## Recommended steps

1. Derive agent DIDs and keypairs with `polisctl derive-agent-identity`.
2. Implement an `AgentVerifier` that validates a DID or VC presentation.
3. Set `session.verified` only after that succeeds.
4. Use `AgentSecretAccess` for every secret read and write.
5. Confine the process if you need to — that is
   shadi's job, not this crate's.

## Next steps

- [CLI Reference](cli.md) — the command surface over the same operations.
- [Architecture](architecture.md) — how the crates depend on each other.
- [Security Notes](security.md) — what verification does and does not prove.
