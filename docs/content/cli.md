# CLI Reference

`polisctl` covers identity, trust and credentials. These commands moved out of
`shadictl`, which keeps sandboxing only — deriving an agent's key, naming it as
a `did:key`, and issuing or checking a credential are identity work.

```text
polisctl <COMMAND>

  credential             Inspect the local OpenID4VC credential vault
  did-from-gpg           Create did:key DID document from a GPG Ed25519 public key
  did-from-github        Create did:key DID document from a public key published on GitHub
  did-from-ssh           Create did:key DID document from an SSH Ed25519 key
  derive-agent-did       Derive an agent DID from a human GPG key
  derive-agent-identity  Derive one or more local agent identities from a human identity source
  verify-agent-identity  Verify an agent identity is derived from a human identity source
```

## Naming a human

The three `did-from-*` commands all do the same thing from different sources:
read an Ed25519 public key, encode it as a `did:key`, and write a DID
document. The DID is a function of the key, so every source that holds the
same key yields the same DID.

### `polisctl did-from-gpg`

Reads an exported OpenPGP key. It does not shell out to `gpg`.

```bash
polisctl did-from-gpg --in /path/to/human-public.asc --out human.did.json
```

| Flag | Meaning |
| --- | --- |
| `-i, --in <FILE>` | Key file to read |
| `-k, --key <SECRET>` | Secret-store reference holding the key instead |
| `-o, --out <FILE>` | Output path (default `did-document.json`) |

### `polisctl did-from-github`

Fetches a key the account has published, and saves the DID and the DID
document in the secret store under `github/<user>/did` and
`github/<user>/diddoc`. `--out <FILE>` also writes the DID document to a file;
it is optional.

```bash
polisctl did-from-github --user octocat --key-type ssh --out github.did.json
```

`--key-type` decides which endpoint is read:

| Value | Endpoint | Notes |
| --- | --- | --- |
| `gpg` (default) | `/users/<u>/gpg_keys` | Needs `GH_TOKEN` (or `GITHUB_TOKEN`) **and** an Ed25519 GPG key |
| `ssh` | `github.com/<u>.keys` | Unauthenticated; takes the first `ssh-ed25519` key |

Use `ssh` when the account's GPG key is RSA — `gpg` then fails with
`no Ed25519 public key found in OpenPGP certificate`. Because that endpoint
needs no token and is publicly readable, anyone can check a human DID against
the account claiming it.

### `polisctl did-from-ssh`

The same from a local SSH key. The input may be a public `ssh-ed25519 AAAA...`
line or an OpenSSH private key; which one it is is detected from the content,
and both halves of a key yield the same DID.

```bash
polisctl did-from-ssh --in ~/.ssh/id_ed25519.pub --out human.did.json
```

| Flag | Meaning |
| --- | --- |
| `-i, --in <FILE>` | Key file to read |
| `-k, --key <SECRET>` | Secret-store reference holding the key instead |
| `--passphrase-secret <SECRET>` | Secret-store reference for the passphrase of an encrypted private key |
| `-o, --out <FILE>` | Output path (default `did-document.json`) |

An encrypted private key needs its passphrase from the secret store via
`--passphrase-secret` (or `POLIS_SSH_PASSPHRASE`). It is never taken as a
literal argument, which would be visible to anyone running `ps`.

## Deriving an agent

Agent identities are derived from human identity material, not minted:

- **KDF** — `HKDF-SHA256`
- **Salt** — `shadi-agent-derive`
- **Input keying material** — bytes from the selected human identity source
- **Info** — the agent name
- **Output** — a 32-byte Ed25519 private key seed

The derived public key becomes the agent's `did:key`. The same human and the
same name always produce the same DID. The input is the human's *secret* key
material, so only the holder of that secret can re-derive a DID. A public key
is not enough.

### `polisctl derive-agent-identity`

The general form. `--source` selects where the human key material comes from:
`gpg` (default), `ssh` (an OpenSSH Ed25519 private key, whose 32-byte seed is
the HKDF root) or `seed` (raw bytes).

```bash
polisctl derive-agent-identity --source ssh --in ~/.ssh/id_ed25519 \
  --name reviewer --out-dir ./identities
```

| Flag | Meaning |
| --- | --- |
| `--source <gpg\|ssh\|seed>` | Where the human key material comes from (default `gpg`) |
| `-n, --name <NAME>` | Agent name; the HKDF info string. Repeat it to derive several agents in one run |
| `-s, --human-secret <SECRET>` | Secret-store reference for the human key |
| `-i, --in <FILE>` | Human key file instead |
| `--prefix <PATH>` | Secret-store prefix for derived keys (default `agent_keys`) |
| `--out-dir <DIR>` | Where the DID documents are written |
| `--no-store` | Write DID documents only; keep keys out of the secret store. Needs `--out-dir` |
| `--human-did-key <SECRET>` | Secret-store reference for the human DID |
| `--ssh-passphrase-secret <SECRET>` | Passphrase reference for an encrypted SSH key |

`--no-store` is for throwaway identities — useful in tests and demos where
leaving keys in the keychain afterwards would be the wrong default. Each run
prints `Wrote DID Document`, `Agent`, `DID` and `Verification Method ID` for
every name. Without `--no-store` it also prints the secret-store keys it wrote
(`<prefix>/<name>/private`, `public`, `did` and `diddoc`, plus `human_did` when
`--human-did-key` is set).

### `polisctl derive-agent-did`

The narrower GPG-only form, taking `-s, --secret`/`-i, --in`, `-n, --name`,
`--prefix` and `-o, --out`. It always stores the derived keys in the secret
store.

### `polisctl verify-agent-identity`

Re-runs the derivation and checks the result matches what is stored, so a
claimed agent identity can be confirmed against the human it says it came
from.

```bash
polisctl verify-agent-identity --source ssh --in ~/.ssh/id_ed25519 --name reviewer
```

It takes the same source flags, plus `--prefix`, `--public-key-key`,
`--did-key` and `--human-did-key` to say which stored values to check against,
and `--require-human-binding` to fail unless a `human_did` value is stored for
the agent. With `--human-did-key` it also checks that the stored value equals
the expected human DID. The human key it needs is the secret one. On success it
prints `verified: true`.

## `polisctl credential`

The local OpenID4VC vault. Vault-wide flags come before the subcommand:

| Flag | Env | Default |
| --- | --- | --- |
| `--db <PATH>` | `POLIS_CREDENTIAL_DB` | — |
| `--key <KEY>` | `POLIS_CREDENTIAL_KEY` | — |
| `--key-name <KEY_NAME>` | `POLIS_CREDENTIAL_KEY_NAME` | `shadi/credential/sqlcipher_key` |
| `--backend <keychain\|sqlcipher>` | `POLIS_CREDENTIAL_BACKEND` | see below |

The vault has its own database, separate from the memory store: whoever can
read credentials must not thereby be able to read memory. Only the `sqlcipher`
backend reads it — the keychain backend needs no database.

Without `--backend`, the vault uses `sqlcipher` when `--db` or `--key` is set
(flag or environment variable). Otherwise it uses the keychain when the secret
store is available, and `sqlcipher` when it is not. On Linux the secret store
counts as available when `POLIS_KEYRING_PASSWORD_FILE` is set.

### `list` and `show`

```bash
polisctl credential list --json
polisctl credential show --id <ID>
polisctl credential show --id <ID> --disclose
```

`list` prints identifiers, types, issuers, expiry and the *names* of the
disclosable claims — never their values. `show` adds values only under
`--disclose`, because revealing them should be a decision rather than a side
effect of looking. Both take `--json`.

### `issue`

Gets a credential from the identity provider by logging in on another device.

```bash
polisctl credential issue \
  --idp https://idp.example \
  --client-id <CLIENT_ID> \
  --email you@example.com \
  --configuration-id <CONFIGURATION_ID> \
  --agent reviewer,planner
```

Every URL the IdP hands back is pinned to the `--idp` origin, and a login by
an account other than `--email` refuses the credential. `--agent` names which
derived identities sign the proof of possession — repeat it or comma-separate
to issue for several from a single login. It reads `POLIS_AGENT_ID` and
defaults to `agent`; the keys are looked up under `--key-prefix`
(default `agent_keys`). When `POLIS_AUTH=did` is set, the key comes from
`POLIS_HUMAN_SEED` (derived per agent name) or `POLIS_AGENT_KEY` (a base64
signing key). Set only one of them. `--key-prefix` is not used. The command prints a JSON array with one entry per agent, and
exits non-zero if any agent failed.

### `fetch-jwks`

```bash
polisctl credential fetch-jwks --idp https://idp.example --out idp-jwks.json
```

Fetches the IdP's signing keys into a file a verifier pins and reads offline —
the one online step, and it needs no vault. The file is written only once the
document has been checked.

### `import` and `delete`

```bash
polisctl credential import --file ./credential.sd-jwt
polisctl credential delete --id <ID>
```

## Environment variables

Read by `polisctl` itself:
`POLIS_CREDENTIAL_DB`, `POLIS_CREDENTIAL_KEY`, `POLIS_CREDENTIAL_KEY_NAME`,
`POLIS_CREDENTIAL_BACKEND`, `POLIS_CREDENTIAL_IDP`,
`POLIS_CREDENTIAL_CLIENT_ID`, `POLIS_CREDENTIAL_EMAIL`,
`POLIS_CREDENTIAL_CONFIGURATION_ID`, `POLIS_AGENT_ID`,
`POLIS_SSH_PASSPHRASE`, `POLIS_AUTH`, `POLIS_HUMAN_SEED`, `POLIS_AGENT_KEY`,
`GH_TOKEN` and `GITHUB_TOKEN`.

Read by the secret store:
`POLIS_SECRET_BACKEND`, `POLIS_KEYRING_PASSWORD_FILE`, `POLIS_KEYRING_PATH`,
`POLIS_OP_VAULT`, `POLIS_OP_ACCOUNT` and `POLIS_OP_BINARY`. See
[Security Notes](security.md#linux-keyring-file-backend).

## Next steps

- [Getting Started](getting_started.md) — these commands in order.
- [Library Guide](api_integration.md) — the same operations from Rust.
