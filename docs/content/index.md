---
title: POLIS
hide:
  - navigation
  - toc
---

<div class="polis-hero" markdown>

<div class="polis-hero__title">

<svg class="polis-hero__mark" viewBox="0 0 240 82" role="img" aria-label="A temple pediment: a triangle over a row of columns" fill="none" stroke="currentColor" stroke-linecap="round" stroke-linejoin="round">
  <path d="M49 45 L120 21 L191 45 Z" fill="currentColor" fill-opacity="0.1" stroke="none"/>
  <path d="M8 50 L120 12 L232 50 Z" stroke-width="3"/>
  <path d="M49 45 L120 21 L191 45 Z" stroke-width="1.5"/>
  <path d="M8 50 H232 M12 58 H228" stroke-width="2.5"/>
  <path d="M30 62 V74 M75 62 V74 M120 62 V74 M165 62 V74 M210 62 V74" stroke-width="6" stroke-linecap="butt"/>
  <path d="M14 78 H226" stroke-width="3"/>
</svg>

<h1>POLIS</h1>

</div>

<p class="polis-hero__tagline">POlicy Layer for the Internet of agentS</p>

<p class="polis-hero__lede">
Who an agent is, and what it may prove. Identity, trust policy and
credentials for software agents, in a few small Rust crates and one CLI.
</p>

[Get started](getting_started.md){ .md-button .md-button--primary }
[Read the overview](overview.md){ .md-button }
[View on GitHub](https://github.com/a2aproject/polis){ .md-button }

</div>

## See it work

<div class="polis-sample" markdown>

Derive an agent's identity from a human key. The same key and the same name
give the same DID every time, so the holder of the human's key can re-derive
and check the result.

```bash
polisctl derive-agent-identity --source ssh --in ./human_ed25519 \
  --name reviewer --out-dir ./identities --no-store
```

```text
Wrote DID Document: ./identities/reviewer.did.json
Agent: reviewer
DID: did:key:z6MkkBApVw8mersZ3nW995Xujrf7qLMXN4nKDgGdqVCTe6fR
Verification Method ID: did:key:z6MkkBApVw8mersZ3nW995Xujrf7qLMXN4nKDgGdqVCTe6fR#z6MkkBApVw8mersZ3nW995Xujrf7qLMXN4nKDgGdqVCTe6fR
```

Change only the name, and you get a different agent:

```bash
polisctl derive-agent-identity --source ssh --in ./human_ed25519 \
  --name planner --out-dir ./identities --no-store
```

```text
DID: did:key:z6MkmV8wYMpDD9Q41YPPDiihJXybMBkMfkvkCwzQ5HncLf4W
```

The [full walkthrough](getting_started.md) takes a few minutes. The steps
above touch neither the network nor the keychain.

</div>

## What POLIS gives you

<div class="grid cards" markdown>

- **Name an agent**

    An Ed25519 key, its `did:key` encoding, and a DID document anyone can
    check. The key is derived from a human identity, so the human who holds that
    key can re-derive it.

    [Getting Started](getting_started.md)

- **Decide whom to believe**

    Bindings, grants, trust anchors and proof freshness. This is the policy
    that turns a presented identity into an admitted one.

    [Architecture](architecture.md)

- **Carry a credential**

    An SD-JWT VC holder and verifier, a DCQL query engine, release policy and
    a local vault. Claim names can be listed. Claim values are disclosed only
    on purpose.

    [CLI Reference](cli.md#polisctl-credential)

- **Keep secrets safe**

    Keychain-backed storage that releases a secret only to a caller that has
    verified its identity first.

    [Security Notes](security.md)

</div>

## Where it fits

POLIS holds the identity and trust layer. It depends on neither of its
consumers.

```mermaid
graph BT
  polis["<b>POLIS</b><br/>who an agent is,<br/>what it may prove"]
  shadi["<b>shadi</b><br/>confines what runs<br/>on a host"]
  bridge["<b>agentbridge</b><br/>connects agents<br/>across hosts"]

  shadi --> polis
  bridge --> polis
```

shadi and
[agentbridge](https://github.com/a2aproject/agentbridge) both sit on polis, and
neither sits on the other. Because polis depends on neither, a consumer can
swap either one out and keep the identity layer.

## Build on it

Five library crates and one CLI, published as `agntcy-polis-*`. The three
leaves depend on nothing else in the workspace.

| Crate | What it holds |
|---|---|
| `agntcy-polis-did` | An Ed25519 identity, its `did:key` encoding, agent key derivation and the JWKS. A leaf. |
| `agntcy-polis-identity` | Bindings, grants, trust anchors, proof freshness, and the OpenPGP and SSH readers. |
| `agntcy-polis-credential` | SD-JWT VC holder and verifier, DCQL, release policy and the vault. |
| `agntcy-polis-secrets` | Keychain-backed secret storage with access verification. A leaf. |
| `agntcy-polis-telemetry` | OpenTelemetry initialisation and tracing sinks. A leaf. |
| `agntcy-polis-cli` | The `polisctl` command line over the crates above. |

See the [Library Guide](api_integration.md) to use the crates directly.

## Status

!!! note "Early days"

    POLIS was split out of shadi and
    carries its full history. You can [install `polisctl`](install.md) with
    Homebrew or build it from source.

## Where to go next

<div class="grid cards" markdown>

- **New here**

    Read the [Overview](overview.md), then
    [install the CLI](install.md) and follow
    [Getting Started](getting_started.md).

- **Integrating**

    Start with the [Library Guide](api_integration.md) and the
    [Architecture](architecture.md) page.

- **Reviewing security**

    Read the [Security Notes](security.md) for what POLIS does and does not
    prove.

- **Contributing**

    Join the [community](community.md) and read
    [CONTRIBUTING.md](https://github.com/a2aproject/polis/blob/main/CONTRIBUTING.md).

</div>
