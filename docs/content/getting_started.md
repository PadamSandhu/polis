# Getting Started

This walks an identity from a human key to a derived agent DID, and checks the
derivation. Steps 1 to 3 touch neither the network nor the keychain, so they
are safe to run on a throwaway key first. Step 4 reads the secret store, so it
needs an identity that was stored: step 2 without `--no-store`.

Build the CLI if you have not already — see [Install the CLI](install.md).

## 1. Name the human

Any Ed25519 key works. If you want one just for this walkthrough:

```bash
ssh-keygen -t ed25519 -N '' -C 'demo@example' -f ./human_ed25519
```

Turn it into a DID document:

```bash
polisctl did-from-ssh --in ./human_ed25519.pub --out human.did.json
```

```text
Wrote DID Document: human.did.json
DID: did:key:z6Mki8eYBBCE7z7QJkqPdw6HSaEYKGJ52f3qcuSWf3tRm1Za
Verification Method ID: did:key:z6Mki8eYBBCE7z7QJkqPdw6HSaEYKGJ52f3qcuSWf3tRm1Za#z6Mki8eYBBCE7z7QJkqPdw6HSaEYKGJ52f3qcuSWf3tRm1Za
```

The DID is a function of the key, not of the file it came from. Running the
same command against the *private* half prints the same DID:

```bash
polisctl did-from-ssh --in ./human_ed25519 --out human-from-private.did.json
```

If the human's key is published on GitHub, `did-from-github --key-type ssh`
reads it with no token at all, which is what lets a third party check a DID
against the account claiming it. That command also saves the DID and the DID
document in the secret store, under `github/<user>/did` and
`github/<user>/diddoc`.

## 2. Derive an agent

```bash
polisctl derive-agent-identity \
  --source ssh \
  --in ./human_ed25519 \
  --name reviewer \
  --out-dir ./identities \
  --no-store
```

```text
Wrote DID Document: ./identities/reviewer.did.json
Agent: reviewer
DID: did:key:z6MkkBApVw8mersZ3nW995Xujrf7qLMXN4nKDgGdqVCTe6fR
Verification Method ID: did:key:z6MkkBApVw8mersZ3nW995Xujrf7qLMXN4nKDgGdqVCTe6fR#z6MkkBApVw8mersZ3nW995Xujrf7qLMXN4nKDgGdqVCTe6fR
```

`--no-store` keeps the derived key out of the secret store — right for a
throwaway identity, wrong for one you intend to use again. It needs
`--out-dir`, so the DID document has somewhere to go. Drop it, and the key is
stored under `--prefix` (default `agent_keys`). On Linux, the secret store needs
`POLIS_KEYRING_PASSWORD_FILE` — see [Security Notes](security.md#linux-keyring-file-backend).

## 3. See that it is derivation, not generation

Run step 2 again, unchanged. The DID is identical — an agent's DID is a
function of the human key and the agent name, so it survives losing the file:

```text
DID: did:key:z6MkkBApVw8mersZ3nW995Xujrf7qLMXN4nKDgGdqVCTe6fR
```

Change only the name, and you get a different agent:

```bash
polisctl derive-agent-identity --source ssh --in ./human_ed25519 \
  --name planner --out-dir ./identities --no-store
```

```text
DID: did:key:z6MkmV8wYMpDD9Q41YPPDiihJXybMBkMfkvkCwzQ5HncLf4W
```

That is the property the rest of POLIS is built on: an agent DID is a function
of one human key and one name. The holder of the human's *secret* key can
re-derive it and check it. Someone with only the human's public key cannot, so
this does not by itself prove to a peer which human an agent belongs to — see
[Security Notes](security.md).

## 4. Check a stored identity

Once an identity *is* stored (step 2 without `--no-store`),
`verify-agent-identity` re-runs the derivation and compares it against what is
held:

```bash
polisctl verify-agent-identity --source ssh --in ./human_ed25519 --name reviewer
```

Add `--require-human-binding` to fail unless the agent is bound to a human
identity rather than merely derivable from one.

## Next steps

- [CLI Reference](cli.md) — every command and flag, including the credential vault.
- [Architecture](architecture.md) — which crate does what.
- [Security Notes](security.md) — what this does and does not prove.
