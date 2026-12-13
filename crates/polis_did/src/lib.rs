// Copyright AGNTCY Contributors (https://github.com/agntcy)
// Copyright A2A Contributors (https://github.com/a2aproject)
// SPDX-License-Identifier: Apache-2.0

//! `did:key` identities and the JWKS derived from them.
//!
//! The bottom of the identity stack: an Ed25519 keypair, its `did:key`
//! encoding, and the JWKS that names a set of such DIDs as a trusted-key set.
//! Everything above — trust policy, credentials, SLIM admission — builds on
//! this, so it depends on nothing of theirs and knows nothing about SLIM.

use std::fmt;

use base64::Engine as _;
use ed25519_dalek::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use ed25519_dalek::{SigningKey, VerifyingKey};
use pkcs8::LineEnding;

/// The largest VP-layer frame, and so the budget a presentation must fit.
/// Lives here because both the framing and `polis_credential` size themselves
/// against it.
pub const VP_MAX_BYTES: usize = 8192;

/// What can go wrong handling a key or a `did:key`.
///
/// Deliberately smaller than the identity crate's error: nothing here talks to
/// a network, a policy or a transport, so there is no variant for any of them.
#[derive(Debug)]
pub enum DidError {
    /// Generating or deriving a key failed.
    KeyGen(String),
    /// Reading or writing PKCS#8 failed.
    Pkcs8(String),
    /// A `did:key` was malformed, or named a method or curve we do not support.
    InvalidDid(String),
}

impl fmt::Display for DidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DidError::KeyGen(message) => write!(f, "{message}"),
            DidError::Pkcs8(message) => write!(f, "{message}"),
            DidError::InvalidDid(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for DidError {}

/// Multicodec prefix for an Ed25519 public key (`0xed` varint-encoded).
pub const ED25519_MULTICODEC: [u8; 2] = [0xed, 0x01];
/// An Ed25519 agent identity: the signing key plus its `did:key`.
pub struct AgentIdentity {
    signing_key: SigningKey,
}

impl AgentIdentity {
    /// Generate a fresh Ed25519 identity.
    pub fn generate() -> Result<Self, DidError> {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).map_err(|e| DidError::KeyGen(e.to_string()))?;
        let id = Self {
            signing_key: SigningKey::from_bytes(&seed),
        };
        seed.iter_mut().for_each(|b| *b = 0);
        Ok(id)
    }

    /// Load an identity from a PKCS#8 PEM private key (as stored in the secret store).
    pub fn from_pkcs8_pem(pem: &str) -> Result<Self, DidError> {
        let signing_key =
            SigningKey::from_pkcs8_pem(pem).map_err(|e| DidError::Pkcs8(e.to_string()))?;
        Ok(Self { signing_key })
    }

    /// Build from a 32-byte Ed25519 signing key, such as the one [`Self::derive`]
    /// produces, so a derived agent and its `did:key` are identical whichever side
    /// builds it.
    pub fn from_signing_key_bytes(bytes: &[u8; 32]) -> Self {
        Self {
            signing_key: SigningKey::from_bytes(bytes),
        }
    }

    /// Derive an agent identity from a human root secret and an agent name, via
    /// HKDF-SHA256 (salt `"shadi-agent-derive"`, info = agent name). One human key
    /// yields many agent DIDs (one per name); which human an agent belongs to is
    /// recorded by the caller's binding store. This is the canonical agent derivation.
    /// The salt keeps its pre-split name: changing it changes every derived DID.
    pub fn derive(human_secret: &[u8], agent_name: &str) -> Result<Self, DidError> {
        if agent_name.trim().is_empty() {
            return Err(DidError::KeyGen(
                "agent name cannot be empty".to_string(),
            ));
        }
        let hk = hkdf::Hkdf::<sha2::Sha256>::new(Some(b"shadi-agent-derive"), human_secret);
        let mut seed = [0u8; 32];
        hk.expand(agent_name.as_bytes(), &mut seed)
            .map_err(|_| DidError::KeyGen("failed to derive agent key".to_string()))?;
        let id = Self::from_signing_key_bytes(&seed);
        seed.iter_mut().for_each(|b| *b = 0);
        Ok(id)
    }

    /// The 32-byte Ed25519 signing (private) key.
    pub fn signing_key_bytes(&self) -> [u8; 32] {
        self.signing_key.to_bytes()
    }

    /// The 32-byte Ed25519 verifying (public) key.
    pub fn verifying_key_bytes(&self) -> [u8; 32] {
        self.signing_key.verifying_key().to_bytes()
    }

    /// Same as [`Self::from_signing_key_bytes`] from a slice (must be 32 bytes).
    pub fn from_signing_key_slice(bytes: &[u8]) -> Result<Self, DidError> {
        let arr: [u8; 32] = bytes
            .try_into()
            .map_err(|_| DidError::KeyGen("Ed25519 signing key must be 32 bytes".to_string()))?;
        Ok(Self::from_signing_key_bytes(&arr))
    }

    /// Serialize the private key as PKCS#8 PEM (for storage in the secret store).
    pub fn to_pkcs8_pem(&self) -> Result<String, DidError> {
        self.signing_key
            .to_pkcs8_pem(LineEnding::LF)
            .map(|pem| pem.to_string())
            .map_err(|e| DidError::Pkcs8(e.to_string()))
    }

    pub fn verifying_key(&self) -> VerifyingKey {
        self.signing_key.verifying_key()
    }

    /// Detached Ed25519 signature over `message` (64 bytes). Used by the
    /// application-layer DID proof — never log the key or the signature
    /// together with the seed.
    pub fn sign_bytes(&self, message: &[u8]) -> [u8; 64] {
        use ed25519_dalek::Signer;
        self.signing_key.sign(message).to_bytes()
    }

    /// This identity's `did:key`.
    pub fn did(&self) -> String {
        encode_did_key(&self.verifying_key())
    }

    /// This identity's public key as a JWK (`kid` = its did:key).
    pub fn public_jwk(&self) -> serde_json::Value {
        verifying_key_to_jwk(&self.verifying_key(), &self.did())
    }

}

/// Encode an Ed25519 public key as a `did:key` (`did:key:z<base58btc(0xed01 || pubkey)>`).
pub fn encode_did_key(vk: &VerifyingKey) -> String {
    let mut bytes = Vec::with_capacity(2 + 32);
    bytes.extend_from_slice(&ED25519_MULTICODEC);
    bytes.extend_from_slice(vk.as_bytes());
    format!("did:key:z{}", bs58::encode(bytes).into_string())
}

/// Parse an Ed25519 `did:key` back into its public key.
pub fn parse_did_key(did: &str) -> Result<VerifyingKey, DidError> {
    let mb = did
        .strip_prefix("did:key:z")
        .ok_or_else(|| DidError::InvalidDid(format!("not a did:key: {did}")))?;
    let decoded = bs58::decode(mb)
        .into_vec()
        .map_err(|e| DidError::InvalidDid(format!("base58: {e}")))?;
    if decoded.len() != 2 + 32 || decoded[0..2] != ED25519_MULTICODEC {
        return Err(DidError::InvalidDid(
            "not an Ed25519 did:key (bad multicodec or length)".to_string(),
        ));
    }
    let key_bytes: [u8; 32] = decoded[2..]
        .try_into()
        .map_err(|_| DidError::InvalidDid("bad key length".to_string()))?;
    VerifyingKey::from_bytes(&key_bytes)
        .map_err(|e| DidError::InvalidDid(format!("bad Ed25519 key: {e}")))
}

fn verifying_key_to_jwk(vk: &VerifyingKey, kid: &str) -> serde_json::Value {
    let x = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(vk.as_bytes());
    serde_json::json!({
        "kty": "OKP",
        "crv": "Ed25519",
        "alg": "EdDSA",
        "use": "sig",
        "kid": kid,
        "x": x,
    })
}

/// Build a JWKS (`{"keys":[...]}`) from a set of `did:key` DIDs — the verifier's
/// trusted-key set, i.e. the cryptographic allow-list. A JWT signed by a DID not
/// in this set has no matching key and fails verification.
pub fn jwks_from_dids<'a, I>(dids: I) -> Result<String, DidError>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut keys = Vec::new();
    for did in dids {
        let vk = parse_did_key(did)?;
        keys.push(verifying_key_to_jwk(&vk, did));
    }
    Ok(serde_json::json!({ "keys": keys }).to_string())
}