// Copyright AGNTCY Contributors (https://github.com/agntcy)
// Copyright A2A Contributors (https://github.com/a2aproject)
// SPDX-License-Identifier: Apache-2.0

//! `polisctl` — identity and credential operations.
//!
//! These commands moved out of `shadictl`, which keeps sandboxing only
//! (agntcy/shadi#648). Deriving an agent's key, naming it as a `did:key`, and
//! issuing, holding or checking a credential are all identity work, so they
//! live with the identity crates rather than with the sandbox.

use std::path::PathBuf;
use std::process::ExitCode;
#[cfg(test)]
use std::sync::{Mutex, OnceLock};

use polis_secrets::SecretStore;
use base64::Engine as _;
use clap::{ArgAction, Parser, Subcommand};
#[cfg(not(test))]
use reqwest::blocking::Client;
#[cfg(not(test))]
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, USER_AGENT};
use serde::Serialize;
use serde_json::{json, Value};
use tracing::{field, info_span};

mod cli_types;
mod credential_command;
mod credential_issue;
mod identity_command;

use cli_types::*;
use credential_command::*;
use identity_command::*;

#[derive(Parser, Debug)]
#[command(name = "polisctl")]
#[command(about = "POLIS: identity, trust and credentials")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    #[command(name = "credential")]
    Credential(CredentialCli),
    #[command(name = "did-from-gpg")]
    DidFromGpg(DidFromGpgArgs),
    #[command(name = "did-from-github")]
    DidFromGitHub(DidFromGitHubArgs),
    #[command(name = "did-from-ssh")]
    DidFromSsh(DidFromSshArgs),
    #[command(name = "derive-agent-did")]
    DeriveAgentDid(DeriveAgentDidArgs),
    #[command(name = "derive-agent-identity")]
    DeriveAgentIdentity(DeriveAgentIdentityArgs),
    #[command(name = "verify-agent-identity")]
    VerifyAgentIdentity(VerifyAgentIdentityArgs),
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Commands::Credential(command) => run_credential_command(command),
        Commands::DidFromGpg(command) => run_did_from_gpg_command(command),
        Commands::DidFromGitHub(command) => run_did_from_github_command(command),
        Commands::DidFromSsh(command) => run_did_from_ssh_command(command),
        Commands::DeriveAgentDid(command) => run_derive_agent_did_command(command),
        Commands::DeriveAgentIdentity(command) => run_derive_agent_identity_command(command),
        Commands::VerifyAgentIdentity(command) => run_verify_agent_identity_command(command),
    }
}

/// `InvalidInput` already says the key is absent, so repeating it adds noise.
pub(crate) fn lookup_failure(message: String, err: &polis_secrets::SecretError) -> String {
    match err {
        polis_secrets::SecretError::InvalidInput => message,
        err => format!("{message}: {err}"),
    }
}

pub(crate) fn secret_bytes_to_utf8(value: &[u8]) -> Result<String, String> {
    String::from_utf8(value.to_vec()).map_err(|_| "secret is not utf-8".to_string())
}

#[cfg(not(test))]
pub(crate) fn open_default_store() -> Box<dyn SecretStore> {
    polis_secrets::default_store()
}

#[cfg(not(test))]
pub(crate) fn open_creating_store() -> Box<dyn SecretStore> {
    polis_secrets::creating_store()
}

#[cfg(test)]
pub(crate) fn open_default_store() -> Box<dyn SecretStore> {
    Box::new(test_store::Fake)
}

#[cfg(test)]
pub(crate) fn open_creating_store() -> Box<dyn SecretStore> {
    Box::new(test_store::Fake)
}

/// These commands read process-wide environment variables, so their tests
/// serialise on one lock rather than racing each other.
#[cfg(test)]
pub(crate) fn lock_test_env() -> std::sync::MutexGuard<'static, ()> {
    test_store::env_lock()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
pub(crate) fn test_store_put(key: &str, secret: &[u8]) {
    test_store::map()
        .lock()
        .expect("test store")
        .insert(key.to_string(), secret.to_vec());
}

#[cfg(test)]
pub(crate) fn test_store_fail_get(key: &str, err: fn() -> polis_secrets::SecretError) {
    test_store::get_failures()
        .lock()
        .expect("test store")
        .insert(key.to_string(), err);
}

#[cfg(test)]
mod test_store {
    use polis_secrets::{SecretError, SecretResult, SecretStore};
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};

    type GetFailures = HashMap<String, fn() -> SecretError>;

    pub(super) fn map() -> &'static Mutex<HashMap<String, Vec<u8>>> {
        static MAP: OnceLock<Mutex<HashMap<String, Vec<u8>>>> = OnceLock::new();
        MAP.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub(super) fn get_failures() -> &'static Mutex<GetFailures> {
        static FAILURES: OnceLock<Mutex<GetFailures>> = OnceLock::new();
        FAILURES.get_or_init(|| Mutex::new(HashMap::new()))
    }

    pub(super) fn env_lock() -> &'static Mutex<()> {
        static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
        LOCK.get_or_init(|| Mutex::new(()))
    }

    pub(super) struct Fake;

    impl SecretStore for Fake {
        fn put(&self, key: &str, secret: &[u8]) -> SecretResult<()> {
            map()
                .lock()
                .map_err(|_| SecretError::StorageFailure)?
                .insert(key.to_string(), secret.to_vec());
            Ok(())
        }

        fn get(&self, key: &str) -> SecretResult<polis_secrets::memory::SecretBytes> {
            if let Some(make_err) = get_failures()
                .lock()
                .map_err(|_| SecretError::StorageFailure)?
                .get(key)
            {
                return Err(make_err());
            }
            let guard = map().lock().map_err(|_| SecretError::StorageFailure)?;
            let value = guard.get(key).ok_or(SecretError::InvalidInput)?.clone();
            Ok(polis_secrets::memory::SecretBytes::new(value))
        }

        fn delete(&self, key: &str) -> SecretResult<()> {
            map()
                .lock()
                .map_err(|_| SecretError::StorageFailure)?
                .remove(key);
            Ok(())
        }

        fn list_keys(&self) -> SecretResult<Vec<String>> {
            Ok(map()
                .lock()
                .map_err(|_| SecretError::StorageFailure)?
                .keys()
                .cloned()
                .collect())
        }
    }
}
