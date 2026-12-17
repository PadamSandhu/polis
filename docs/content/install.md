# Install the CLI

You can install `polisctl` with the install script (Linux, macOS and Windows),
Homebrew (macOS and Linux), WinGet (Windows), `cargo install agntcy-polis-cli`,
or build it from source. Each release also carries prebuilt archives, with a
SHA-256 checksum, on the
[releases page](https://github.com/a2aproject/polis/releases).

## Install script

The install script downloads the release archive for your platform, checks its
SHA-256 checksum and installs `polisctl`. It never asks for administrator
rights.

On Linux and macOS, run it with `bash` (it does not work with `sh`):

```bash
bash <(curl -fsSL https://raw.githubusercontent.com/a2aproject/polis/main/install.sh)
```

On Windows, [WinGet](#winget) is the preferred route. As a fallback, run the
PowerShell script in Windows PowerShell 5.1 or PowerShell 7+:

```powershell
irm https://raw.githubusercontent.com/a2aproject/polis/main/install.ps1 | iex
```

Both scripts read these environment variables:

| Variable | Effect |
|---|---|
| `POLISCTL_VERSION` | Install a specific version, such as `0.2.1`, `v0.2.1` or `agntcy-polis-cli-v0.2.1`. Default: the latest release. |
| `POLISCTL_INSTALL_DIR` | Directory for the binary. |
| `GITHUB_TOKEN` | Optional token for the GitHub API lookup of the latest release, to avoid anonymous rate limits. |

Without `POLISCTL_INSTALL_DIR`, the binary goes to:

- **Linux and macOS:** `/usr/local/bin` when run as root, otherwise
  `$XDG_BIN_HOME` if set, otherwise `~/.local/bin`.
- **Windows:** `%LOCALAPPDATA%\Programs\polisctl`.

If that directory is not on `PATH`, the script prints the command to add it.
For example, to pin a version on Windows:

```powershell
$env:POLISCTL_VERSION = "0.2.1"
irm https://raw.githubusercontent.com/a2aproject/polis/main/install.ps1 | iex
```

The scripts cover the same platforms as the release archives: Linux `x86_64`
and `aarch64`, macOS on Apple silicon, and Windows `x86_64` and `aarch64`. On
ARM64 Windows the script installs the native build. Releases published before
that build existed carry only the `x86_64` archive, so the script falls back to
it, and ARM64 Windows runs it under emulation.

## Homebrew

```bash
brew tap a2aproject/polis https://github.com/a2aproject/polis
brew install a2aproject/polis/polisctl
```

!!! warning "Trust the tap first"
    `a2aproject/polis` is a third-party tap, not part of the official Homebrew
    repositories. A formula is Ruby code that Homebrew runs on your machine.
    Tap it only if you trust this repository. To check what you will install,
    read
    [`Formula/polisctl.rb`](https://github.com/a2aproject/polis/blob/main/Formula/polisctl.rb)
    before you run `brew install`. The formula downloads the release archive
    and checks its SHA-256 checksum.

The formula covers macOS on Apple silicon (`arm64`) and Linux (`x86_64` and
`aarch64`). There is no Intel macOS build, use [Build](#build) instead.

## WinGet

```powershell
winget install --id AGNTCY.polisctl -e
```

If WinGet is not available, use the [install script](#install-script).

## Requirements

The toolchain is pinned in `rust-toolchain.toml` (currently 1.100.0); the
workspace MSRV is 1.98. `rustup` picks the pinned toolchain up automatically
inside a checkout.

Some commands need platform support:

- **OpenPGP input** (`did-from-gpg`, `derive-agent-did`, and
  `derive-agent-identity --source gpg`) reads an exported key file. It does not
  shell out to `gpg`.
- **Secret storage** depends on the platform. On macOS it is the login
  keychain. On Linux it is an encrypted keyring file, and it stays off until
  `POLIS_KEYRING_PASSWORD_FILE` names a password file — see
  [Security Notes](security.md#linux-keyring-file-backend). On other systems,
  including Windows, the built-in store does nothing, so commands that save to
  the secret store fail. Set `POLIS_SECRET_BACKEND=onepassword` to use
  1Password instead; see [Security Notes](security.md#1password-backend).

## Build

```bash
git clone https://github.com/a2aproject/polis
cd polis
cargo build --release -p agntcy-polis-cli
```

The binary lands at `target/release/polisctl`. Put it on `PATH`, or run it
through cargo:

```bash
cargo run -p agntcy-polis-cli -- --help
```

## Check it

```bash
polisctl --help
```

It should list `credential`, `did-from-gpg`, `did-from-github`,
`did-from-ssh`, `derive-agent-did`, `derive-agent-identity` and
`verify-agent-identity`.

## Next steps

- [Getting Started](getting_started.md) — derive an agent identity.
- [CLI Reference](cli.md) — every command and flag.
