# Security Notes

This library targets confidentiality for agent secrets at rest and in memory.
It does not assume a hostile OS for v1.

!!! info "Reporting a vulnerability"

    Report security issues privately with
    [GitHub private vulnerability reporting](https://github.com/a2aproject/polis/security/advisories/new),
    not via the public issue tracker. The project tracks and publishes
    advisories in the [GitHub Security Advisories space](https://github.com/a2aproject/polis/security/advisories) —
    see [SECURITY.md](https://github.com/a2aproject/polis/blob/main/SECURITY.md) for
    the full disclosure and coordination process.

OpenPGP key handling is performed in-process via `sequoia-openpgp` rather than
shelling out to `gpg`.

## Agent key derivation

POLIS derives local agent keys from human identity material using:

- KDF: `HKDF-SHA256`
- Salt: `shadi-agent-derive`
- IKM: human source bytes — see the sources below
- Info: agent name

The salt keeps the name it had before the split. It is part of the
derivation: changing it changes every derived DID, so it must not be renamed.

The 32-byte HKDF output becomes an Ed25519 private key seed. POLIS stores the
derived public key and computes `did:key` from that key.

### Human identity sources

| `--source` | IKM | Human DID |
|---|---|---|
| `gpg` | OpenPGP secret-key material as stored | `did-from-gpg`, or `did-from-github` (Ed25519 GPG key only) |
| `ssh` | the key's 32-byte Ed25519 seed | `did-from-ssh`, or `did-from-github --key-type ssh` |
| `seed` | the stored bytes verbatim | none — the root is not a published key |

Sources are not interchangeable: each produces different agent DIDs for the same
agent name, because the IKM differs.

The `ssh` source uses the key's **seed** rather than the key file's bytes,
because the OpenSSH container is not a stable encoding — re-encrypting with a new
passphrase rewrites the file while the key is unchanged. Deriving from the file
would silently change every agent DID. (`gpg` predates this and hashes its stored
material, so re-exporting a GPG key can change its derived agents.)

Only `ssh-ed25519` is accepted. Hardware-backed `sk-ssh-ed25519` keys expose no
private key and cannot root a derivation.

An SSH passphrase is read from the secret store
(`--ssh-passphrase-secret <ref>`) or `POLIS_SSH_PASSPHRASE`, never from a command
-line argument, which would be visible to any local process via `ps`.

Because an SSH key is normally published at `github.com/<user>.keys`, the human
DID derived from its public half is verifiable by anyone against the account that
claims it — the private half never leaves the machine. That public binding is
what "sign in with GitHub" contributes; it is not secret material. What it does
**not** yet establish is that a given agent belongs to that human when a
remote listener admits it — see the note below.

## Human-to-agent linkage verification

Use `polisctl verify-agent-identity` to recompute the expected agent key and
DID from the same human source and compare them to stored values.

If a human DID binding is stored (`{prefix}/{agent}/human_did`), verification
can additionally assert that the binding matches a specific human DID key.

This check is local and offline. It needs the human's *secret* key material,
because that is the input to the derivation; a peer that holds only the human
DID cannot repeat it. The `human_did` value is a string kept in the secret
store, not a signature. The library also has signed binding certificates
(`polis_identity::binding`: the human key signs the agent DID, and any peer
that holds the human DID can check it), but `polisctl` does not issue them.

On the wire, a transport that admits peers by
DID — such as [agentbridge](https://github.com/a2aproject/agentbridge)'s — verifies
the *agent* DID against its allow-list, while the human DID is carried for
display and is not verified, so a peer cannot currently prove which human an
agent belongs to.

This is the trust bootstrap path end to end — from human identity material to
gated secret and memory access:

```mermaid
flowchart LR
  Source[Human identity source] --> Derive[Derive agent identity]
  Derive --> Register[Register trusted secrets]
  Register --> Verify[Verify session and operator context]
  Verify --> Access[Authorize secret access]
  Access --> Protect[Release memory key]
  Protect --> Persist[Persist encrypted state]
```

1. Human identity material is imported or derived.
2. POLIS stores agent keys, DIDs, and optional provenance bindings in the secret store.
3. Session verification gates later reads.
4. The SQLCipher memory key is retrieved through the same secret-control path rather than living in plaintext config.

## Linux keyring file backend

On Linux the default secret store is an encrypted keyring file, a SQLCipher
database, unlocked with the password in the file named by
`POLIS_KEYRING_PASSWORD_FILE`. It needs no D-Bus or daemon, so it works
headless and in containers. Without that variable the store is unavailable.

- The keyring defaults to `~/.shadi/keyring/agent_secrets.db`
  (`POLIS_KEYRING_PATH` overrides it), outside the home directories the
  Compatibility profile grants (`~/.config`, `~/.local`, `~/.cache`).
- Relative paths are rejected, so the keyring can't land in a granted working
  directory by accident.
- Only key provisioning (`polisctl derive-agent-identity` and
  `polisctl derive-agent-did`, or a consumer's own key-storing command)
  creates a keyring; everything else fails with `StoreNotFound` until it
  exists.
- SQLCipher checks the password on every open, also for a keyring with no
  keys. An empty file would take any password, so it is refused instead of
  being written. A password file with a NUL byte is refused, so the password
  never reaches an error message.
- SQLite's file locks keep concurrent processes from losing updates; a write
  gives up after 10 seconds rather than hang on a stuck process. A keyring
  that is renamed or removed during a write reports `StoreNotFound` instead of
  writing to the old file. A read that finds an interrupted write rolls it
  back, which needs write access to the keyring.
- Each call opens the keyring and closes it again, so neither the derived key
  nor decrypted pages stay in memory between calls.
- The store counts as configured, and the credential vault picks it, whenever
  `POLIS_KEYRING_PASSWORD_FILE` is set, also inside a sandbox that denies the
  file. A credential issued on the host is then not silently missing in the
  sandbox: reading it fails until the sandbox can read the keyring, or both
  sides set `POLIS_CREDENTIAL_BACKEND=sqlcipher`.
- A consumer that launches a harness is expected to withhold
  `POLIS_KEYRING_PATH` and `POLIS_KEYRING_PASSWORD_FILE` from it; agentbridge
  does.

Unlike the macOS keychain, there is no per-application access control: a
process that can read both the keyring and its password file can decrypt every
item, and one that can write the keyring can delete or roll back items. The only
protection is that the sandbox confining the process doesn't grant either
file, and Landlock can't carve a file out of a granted directory. The grants
below are SHADI's; under any sandbox, keep
both files out of every grant:

- **The working directory.** Every profile and preset grants `.`, so running
  a sandboxed process from `$HOME` or `~/.shadi` exposes the default
  keyring.
- **Explicit grants** that contain them, read or write: `--allow $HOME`,
  `--read $HOME`, `--allow ~/.shadi`.
- **Paths every Linux sandbox can read:** `/etc`, `/usr` and `/lib*`; under
  the Compatibility profile also `/tmp`, `/var/tmp`, `/run`, `~/.config`,
  `~/.local` and `~/.cache`. Don't put the password file there, for example
  under `/run/secrets` with the Compatibility profile.

Create the password from random bytes and keep it private, for example
`(umask 077; head -c 32 /dev/urandom | base64 > keyring-password)`.

## 1Password backend

The `shadi` tag and the `shadi` vault are the names used before the split. They
are kept so that stored items still resolve.

When `POLIS_SECRET_BACKEND=onepassword` is set, secrets are stored in a
1Password vault instead of the OS keychain. The backend shells out to the `op`
CLI (1Password CLI v2). No secrets are cached in memory beyond the lifetime of
each operation.

- Items are stored as Secure Notes with base64-encoded content, tagged `shadi`.
- For CI/headless environments, set `OP_SERVICE_ACCOUNT_TOKEN` (never stored
  by POLIS; consumed directly by `op`).
- The vault name defaults to `shadi` and can be overridden via `POLIS_OP_VAULT`.

## Secrets released to a verified agent

`polis_secrets` stores a secret and releases it only to a caller that has
verified its identity first. What happens to the secret *after* release is the
consumer's concern, not this crate's: a sandbox may hand it to a child process
through a broker rather than the environment, and
shadi documents that machinery.

Two properties hold regardless of the consumer:

- **Verification precedes access.** A caller that has not verified gets
  `NotAuthorized` rather than the value.
- **Disclosure is a decision.** Nothing in POLIS prints a claim value or a
  secret as a side effect of listing or inspecting it.

## Threat model

### Secrets and credential theft

- **Stopped**: Reading secrets without verification.
- **Stopped**: Exfiltration of secrets from disk when keystore access is denied.
- **Stopped**: Accidental logging of secrets by non-verified sessions.
- **Mitigated**: In-memory exposure via zeroization and limited lifetime.

### Identity spoofing and provenance ambiguity

- **Stopped**: Undetected key substitution when `verify-agent-identity` is used.
- **Mitigated**: Agent ownership ambiguity, via the stored `human_did` binding
  plus verification.

### Credential disclosure

- **Stopped**: Claim values leaking from a listing — `credential list` and
  `credential show` print claim *names*; values appear only under
  `--disclose`.
- **Stopped**: A credential issued against the wrong account — a login by any
  address other than `--email` refuses it.
- **Stopped**: An IdP redirecting issuance elsewhere — every URL it returns is
  pinned to the `--idp` origin.

### Threat-to-control mapping

| Threat | Control | Outcome |
| --- | --- | --- |
| Unverified secret access | DID/VC verifier + `AgentSecretAccess` | Blocked |
| Secret theft at rest | OS keystore storage | Blocked |
| Agent identity substitution | HKDF derivation + `verify-agent-identity` | Blocked (with verification) |
| Credential value disclosure by accident | Names listed, values only on `--disclose` | Blocked |
| Issuance to the wrong account | `--email` match + origin pinning | Blocked |

!!! warning "Non-goals and residual risks"

    - Protecting against a fully compromised host OS or kernel-level malware.
    - Confining what a process may read, write, execute or reach. That is
      shadi's job, and nothing here
      substitutes for it.
    - Protecting a secret once it has been explicitly disclosed into a process
      POLIS does not control.
    - Metadata privacy: who holds which credential type may be inferable from
      a vault listing.

## Next steps

- [Architecture](architecture.md) — where each control lives.
- [CLI Reference](cli.md#polisctl-credential) — the credential vault's disclosure rules.
- [Library Guide](api_integration.md) — verifying before releasing a secret, from Rust.
