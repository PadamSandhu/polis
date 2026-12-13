// Copyright AGNTCY Contributors (https://github.com/agntcy)
// Copyright A2A Contributors (https://github.com/a2aproject)
// SPDX-License-Identifier: Apache-2.0

//! Argument types for polisctl's commands.

use super::*;

#[derive(Parser, Debug)]
#[command(name = "credential", about = "Inspect the local OpenID4VC credential vault")]
pub(crate) struct CredentialCli {
    /// Its own database, not the memory one: whoever can read credentials
    /// must not thereby be able to read memory. Only the sqlcipher backend
    /// reads it; the keychain needs no database.
    #[arg(long, env = "POLIS_CREDENTIAL_DB", value_name = "PATH")]
    pub(crate) db: Option<PathBuf>,

    #[arg(long, env = "POLIS_CREDENTIAL_KEY")]
    pub(crate) key: Option<String>,

    #[arg(long = "key-name", env = "POLIS_CREDENTIAL_KEY_NAME", default_value = "shadi/credential/sqlcipher_key")]
    pub(crate) key_name: String,

    /// Force a backend instead of taking the default.
    #[arg(long, env = "POLIS_CREDENTIAL_BACKEND", value_name = "keychain|sqlcipher")]
    pub(crate) backend: Option<String>,

    #[command(subcommand)]
    pub(crate) command: CredentialCommand,
}

#[derive(Subcommand, Debug)]
pub(crate) enum CredentialCommand {
    /// Identifiers, types, issuers, expiry and the *names* of the disclosable
    /// claims — never their values.
    List {
        #[arg(long)]
        json: bool,
    },
    Show {
        #[arg(long)]
        id: String,
        /// Print the claim values too. Revealing them is a decision, not a
        /// side effect of looking.
        #[arg(long)]
        disclose: bool,
        #[arg(long)]
        json: bool,
    },
    Delete {
        #[arg(long)]
        id: String,
    },
    /// Read a credential from a file — how a hand-issued fixture gets in
    /// before the issuance command exists.
    Import {
        #[arg(long, value_name = "PATH")]
        file: PathBuf,
    },
    /// Get a credential from the IdP by logging in on another device.
    Issue {
        /// The IdP base URL; every URL it hands back is pinned to this origin.
        #[arg(long, env = "POLIS_CREDENTIAL_IDP", value_name = "URL")]
        idp: String,
        #[arg(long = "client-id", env = "POLIS_CREDENTIAL_CLIENT_ID")]
        client_id: String,
        /// The account expected to log in; a mismatch refuses the credential.
        #[arg(long, env = "POLIS_CREDENTIAL_EMAIL")]
        email: String,
        #[arg(long = "configuration-id", env = "POLIS_CREDENTIAL_CONFIGURATION_ID")]
        configuration_id: String,
        /// Which derived agent identities sign the proof of possession; repeat
        /// or comma-separate to issue for several from one login.
        #[arg(long, env = "POLIS_AGENT_ID", default_value = "agent", value_delimiter = ',')]
        agent: Vec<String>,
        /// Secret-store prefix the agent keys were derived under.
        #[arg(long = "key-prefix", default_value = "agent_keys")]
        key_prefix: String,
    },
    /// Fetch the IdP's signing keys into a file a listener pins and reads
    /// offline. The one online step; needs no vault.
    FetchJwks {
        /// The IdP base URL; the key set must be served from this origin.
        #[arg(long, env = "POLIS_CREDENTIAL_IDP", value_name = "URL")]
        idp: String,
        /// Written only once the document has been checked.
        #[arg(long, value_name = "PATH")]
        out: PathBuf,
    },
}

#[derive(Parser, Debug)]
#[command(name = "did-from-gpg", about = "Create did:key DID document from a GPG Ed25519 public key")]
pub(crate) struct DidFromGpgArgs {
    #[arg(
        short = 'k',
        long = "key",
        value_name = "SECRET",
        required_unless_present = "input",
        conflicts_with = "input"
    )]
    pub(crate) key_ref: Option<String>,

    #[arg(
        short = 'i',
        long = "in",
        value_name = "FILE",
        required_unless_present = "key_ref",
        conflicts_with = "key_ref"
    )]
    pub(crate) input: Option<PathBuf>,

    #[arg(short = 'o', long = "out", value_name = "FILE", default_value = "did-document.json")]
    pub(crate) out_file: PathBuf,
}

#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GitHubKeyType {
    /// `/users/<u>/gpg_keys`; needs GH_TOKEN and an Ed25519 GPG key.
    Gpg,
    /// `github.com/<u>.keys`; unauthenticated, picks the first ssh-ed25519 key.
    Ssh,
}

#[derive(Parser, Debug)]
#[command(
    name = "did-from-github",
    about = "Create did:key DID document from a public key published on GitHub"
)]
pub(crate) struct DidFromGitHubArgs {
    #[arg(long = "user", value_name = "USERNAME")]
    pub(crate) user: String,

    /// Which published key to read. `ssh` needs no token and is the only option
    /// that works when the account's GPG key is not Ed25519.
    #[arg(long = "key-type", value_enum, default_value = "gpg")]
    pub(crate) key_type: GitHubKeyType,

    #[arg(long = "out", value_name = "FILE")]
    pub(crate) out_file: Option<PathBuf>,
}

#[derive(Parser, Debug)]
#[command(
    name = "did-from-ssh",
    about = "Create did:key DID document from an SSH Ed25519 key (public line or private key)"
)]
pub(crate) struct DidFromSshArgs {
    /// Secret-store reference holding the key.
    #[arg(
        short = 'k',
        long = "key",
        value_name = "SECRET",
        required_unless_present = "input",
        conflicts_with = "input"
    )]
    pub(crate) key_ref: Option<String>,

    /// File holding the key. An `ssh-ed25519 AAAA...` line or an OpenSSH private
    /// key; which one it is is detected from the content.
    #[arg(
        short = 'i',
        long = "in",
        value_name = "FILE",
        required_unless_present = "key_ref",
        conflicts_with = "key_ref"
    )]
    pub(crate) input: Option<PathBuf>,

    /// Secret-store reference holding the passphrase, when the key is an
    /// encrypted private key. Never passed as a literal: an argument would be
    /// visible to anyone running `ps`. `POLIS_SSH_PASSPHRASE` is also honoured.
    #[arg(long = "passphrase-secret", value_name = "SECRET")]
    pub(crate) passphrase_secret: Option<String>,

    #[arg(short = 'o', long = "out", value_name = "FILE", default_value = "did-document.json")]
    pub(crate) out_file: PathBuf,
}

#[derive(Parser, Debug)]
#[command(name = "derive-agent-did", about = "Derive an agent DID from a human GPG key")]
pub(crate) struct DeriveAgentDidArgs {
    #[arg(
        short = 's',
        long = "secret",
        value_name = "SECRET",
        required_unless_present = "input",
        conflicts_with = "input"
    )]
    pub(crate) key_ref: Option<String>,

    #[arg(
        short = 'i',
        long = "in",
        value_name = "FILE",
        required_unless_present = "key_ref",
        conflicts_with = "key_ref"
    )]
    pub(crate) input: Option<PathBuf>,

    #[arg(short = 'n', long = "name", value_name = "NAME")]
    pub(crate) agent_name: String,

    #[arg(long = "prefix", value_name = "PATH", default_value = "agent_keys")]
    pub(crate) prefix: String,

    #[arg(short = 'o', long = "out", value_name = "FILE")]
    pub(crate) out_file: Option<PathBuf>,
}

#[derive(clap::ValueEnum, Clone, Copy, Debug)]
pub(crate) enum HumanIdentitySource {
    Gpg,
    Seed,
    /// An OpenSSH Ed25519 private key; its 32-byte seed is the HKDF root
    /// (agntcy/shadi#140).
    Ssh,
}

#[derive(Parser, Debug)]
#[command(name = "derive-agent-identity", about = "Derive one or more local agent identities from a human identity source")]
pub(crate) struct DeriveAgentIdentityArgs {
    #[arg(long = "source", value_enum, default_value = "gpg")]
    pub(crate) source: HumanIdentitySource,

    #[arg(
        short = 's',
        long = "human-secret",
        value_name = "SECRET",
        required_unless_present = "input",
        conflicts_with = "input"
    )]
    pub(crate) human_key_ref: Option<String>,

    #[arg(
        short = 'i',
        long = "in",
        value_name = "FILE",
        required_unless_present = "human_key_ref",
        conflicts_with = "human_key_ref"
    )]
    pub(crate) input: Option<PathBuf>,

    #[arg(short = 'n', long = "name", value_name = "NAME", action = ArgAction::Append, required = true)]
    pub(crate) agent_names: Vec<String>,

    #[arg(long = "prefix", value_name = "PATH", default_value = "agent_keys")]
    pub(crate) prefix: String,


    /// Secret-store reference holding the SSH key passphrase (`--source ssh`
    /// with an encrypted key). Never a literal argument — that would be visible
    /// via `ps`. `POLIS_SSH_PASSPHRASE` is also honoured.
    #[arg(long = "ssh-passphrase-secret", value_name = "SECRET")]
    pub(crate) ssh_passphrase_secret: Option<String>,
    #[arg(long = "human-did-key", value_name = "SECRET")]
    pub(crate) human_did_key: Option<String>,

    #[arg(long = "out-dir", value_name = "DIR")]
    pub(crate) out_dir: Option<PathBuf>,

    /// Only write the DID documents to --out-dir and keep the keys out of the
    /// secret store, for throwaway identities.
    #[arg(long = "no-store", requires = "out_dir")]
    pub(crate) no_store: bool,
}

#[derive(Parser, Debug)]
#[command(name = "verify-agent-identity", about = "Verify an agent identity is derived from a human identity source")]
pub(crate) struct VerifyAgentIdentityArgs {
    #[arg(long = "source", value_enum, default_value = "gpg")]
    pub(crate) source: HumanIdentitySource,

    #[arg(
        short = 's',
        long = "human-secret",
        value_name = "SECRET",
        required_unless_present = "input",
        conflicts_with = "input"
    )]
    pub(crate) human_key_ref: Option<String>,

    #[arg(
        short = 'i',
        long = "in",
        value_name = "FILE",
        required_unless_present = "human_key_ref",
        conflicts_with = "human_key_ref"
    )]
    pub(crate) input: Option<PathBuf>,

    #[arg(short = 'n', long = "name", value_name = "NAME")]
    pub(crate) agent_name: String,

    #[arg(long = "prefix", value_name = "PATH", default_value = "agent_keys")]
    pub(crate) prefix: String,

    /// Secret-store reference holding the SSH key passphrase (`--source ssh`
    /// with an encrypted key). Never a literal argument — that would be visible
    /// via `ps`. `POLIS_SSH_PASSPHRASE` is also honoured.
    #[arg(long = "ssh-passphrase-secret", value_name = "SECRET")]
    pub(crate) ssh_passphrase_secret: Option<String>,

    #[arg(long = "public-key-key", value_name = "SECRET")]
    pub(crate) public_key_key: Option<String>,

    #[arg(long = "did-key", value_name = "SECRET")]
    pub(crate) did_key: Option<String>,

    #[arg(long = "human-did-key", value_name = "SECRET")]
    pub(crate) human_did_key: Option<String>,

    #[arg(long = "require-human-binding", action = ArgAction::SetTrue)]
    pub(crate) require_human_binding: bool,
}
