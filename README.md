# POLIS

[![CI](https://github.com/a2aproject/polis/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/a2aproject/polis/actions/workflows/ci.yml)
[![Crates](https://github.com/a2aproject/polis/actions/workflows/release-rust.yml/badge.svg?branch=main)](https://github.com/a2aproject/polis/actions/workflows/release-rust.yml)
[![codecov](https://codecov.io/gh/a2aproject/polis/branch/main/graph/badge.svg)](https://codecov.io/gh/a2aproject/polis)
[![OpenSSF Scorecard](https://api.scorecard.dev/projects/github.com/a2aproject/polis/badge)](https://scorecard.dev/viewer/?uri=github.com/a2aproject/polis)
[![OpenSSF Best Practices](https://www.bestpractices.dev/projects/17382/badge)](https://www.bestpractices.dev/projects/17382)

**POLIS** — POlicy Layer for the Internet of agentS — is who an agent is and
what it may prove. It holds the identity and trust layer that the other two
repositories build on: `did:key` identities, the trust policy that decides
which of them to believe, and the verifiable credentials they present.

It depends on neither of its consumers. [`agntcy/shadi`](https://github.com/agntcy/shadi)
confines what runs on a host; [`a2aproject/agentbridge`](https://github.com/a2aproject/agentbridge)
connects agents across hosts. Both sit on polis, and neither sits on the
other.

## What is here

- **DID core** — an Ed25519 identity, its `did:key` encoding, and the JWKS
  derived from a set of them. A leaf: no workspace dependencies and no
  transport.
- **Identity and trust policy** — bindings, grants, trust anchors, proof
  freshness and the verifiable-presentation layer.
- **Credentials** — an SD-JWT VC holder and verifier, a DCQL query engine,
  release policy and a credential vault.
- **Secrets** — keychain-backed storage with access verification.
- **Telemetry** — OpenTelemetry initialisation and tracing sinks.

## Install polisctl

```bash
cargo install agntcy-polis-cli
```

Each `agntcy-polis-cli` release from the first one cut after the release
pipeline landed also carries prebuilt archives for Linux (`x86_64` and
`aarch64`), macOS (`arm64`) and Windows (`x86_64`). Each has a SHA-256
checksum, a Sigstore bundle and a build-provenance attestation. Releases cut
after the native Windows arm64 build was added also carry a Windows `aarch64`
archive. A Homebrew formula and a WinGet manifest follow the release:

```bash
brew tap a2aproject/polis https://github.com/a2aproject/polis
brew install a2aproject/polis/polisctl
```

> **Note:** `a2aproject/polis` is a third-party tap, not part of the official
> Homebrew repositories. A formula is Ruby code that Homebrew runs on your
> machine. Tap it only if you trust this repository. To check what you will
> install, read
> [`Formula/polisctl.rb`](https://github.com/a2aproject/polis/blob/main/Formula/polisctl.rb)
> before you run `brew install`. The formula downloads the release archive and
> checks its SHA-256 checksum.

```powershell
winget install --id AGNTCY.polisctl -e
```

Or use the install script, which downloads the latest release archive, checks
its SHA-256 checksum and installs `polisctl`. On Linux and macOS:

```bash
bash <(curl -fsSL https://raw.githubusercontent.com/a2aproject/polis/main/install.sh)
```

On Windows, as a fallback when WinGet is not an option (PowerShell 5.1 or 7+):

```powershell
irm https://raw.githubusercontent.com/a2aproject/polis/main/install.ps1 | iex
```

Set `POLISCTL_VERSION` to pin a version and `POLISCTL_INSTALL_DIR` to choose
where the binary goes. See [Install the CLI](docs/content/install.md#install-script)
for the defaults.

There is no Intel macOS build: use `cargo install` there.

## Status

This repository was split out of [`agntcy/shadi`](https://github.com/agntcy/shadi)
and carries its full history. The crates that belong to the other two
repositories have moved out: both depend on polis, and polis depends on
neither. Tracked in [agntcy/shadi#647](https://github.com/agntcy/shadi/issues/647).

What this repository publishes is named `agntcy-polis-*`. The versions already
released as `agntcy-shadi-*` keep resolving, so nothing depending on them has
to move.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Commits must be signed off (DCO).

## Licence

Apache-2.0. See [LICENSE.md](LICENSE.md).
