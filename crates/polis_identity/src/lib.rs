// Copyright AGNTCY Contributors (https://github.com/agntcy)
// Copyright A2A Contributors (https://github.com/a2aproject)
// SPDX-License-Identifier: Apache-2.0

//! DID identity primitives.
//!
//! Ed25519 agent identities expressed as `did:key`, with the key material and
//! encodings SLIM's JWT identity layer needs:
//! - PKCS#8 PEM private key (signer / `Encoding` key),
//! - JWK / JWKS public keys (verifier / `Decoding` key set = the DID allow-list).
//!
//! Only `did:key` with Ed25519 is supported (per the DID design note).

use std::fmt;

pub use polis_did::{
    encode_did_key, jwks_from_dids, parse_did_key, AgentIdentity, DidError,
    ED25519_MULTICODEC, VP_MAX_BYTES,
};


pub mod binding;
pub mod channel_request;
pub mod config;
pub mod did_document;
pub mod env;
pub mod did_proof;
pub mod freshness;
pub mod grant;
#[cfg(feature = "openpgp")]
pub mod openpgp;
pub mod provider;
pub mod ssh;
pub mod trust_anchor;
pub mod verifier;
pub mod vp_layer;

pub use env::agent_identity_from_env;
pub use binding::{
    issue_binding, looks_like_binding, split_binding, verify_binding, VerifiedBinding,
};
pub use did_proof::{
    looks_like_did_proof, sign_message_from_env, unwrap_signed_message, wrap_signed_message,
    VerifiedPayload, DID_PROOF_HEADER_MAX_BYTES, DID_PROOF_PAYLOAD_MAX_BYTES,
};
pub use freshness::{
    seal_and_sign, verify_and_open, verify_and_open_deferred, Opened, ReplayCache, Sealed,
};
pub use grant::{issue_grant, verify_grant, ChannelGrant, GrantAction, GrantRole};
pub use provider::DidKeyProvider;
pub use trust_anchor::{DeclaredKeysAnchor, KeyListFetcher, PublishedKeysAnchor, TrustAnchor};
pub use verifier::{DidKeyVerifier, DID_JWT_AUDIENCE};
pub use vp_layer::{looks_like_vp, split_vp, wrap_vp};


#[derive(Debug)]
pub enum IdentityError {
    KeyGen(String),
    Pkcs8(String),
    InvalidDid(String),
    Config(String),
    Proof(String),
}

impl fmt::Display for IdentityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IdentityError::KeyGen(e) => write!(f, "key generation failed: {e}"),
            IdentityError::Pkcs8(e) => write!(f, "PKCS#8 error: {e}"),
            IdentityError::InvalidDid(e) => write!(f, "invalid did:key: {e}"),
            IdentityError::Config(e) => write!(f, "auth configuration error: {e}"),
            IdentityError::Proof(e) => write!(f, "DID proof error: {e}"),
        }
    }
}

impl std::error::Error for IdentityError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            _ => None,
        }
    }
}

/// Key and `did:key` failures arrive from the DID core, which has no variant
/// for anything above it.
impl From<DidError> for IdentityError {
    fn from(err: DidError) -> Self {
        match err {
            DidError::KeyGen(message) => IdentityError::KeyGen(message),
            DidError::Pkcs8(message) => IdentityError::Pkcs8(message),
            DidError::InvalidDid(message) => IdentityError::InvalidDid(message),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn did_key_round_trips_through_parse() {
        let id = AgentIdentity::generate().unwrap();
        let did = id.did();
        assert!(did.starts_with("did:key:z"));
        let parsed = parse_did_key(&did).unwrap();
        assert_eq!(parsed.as_bytes(), id.verifying_key().as_bytes());
    }

    #[test]
    fn derive_is_deterministic_and_name_scoped() {
        let human = b"human-root-secret";
        let a1 = AgentIdentity::derive(human, "agent-a").unwrap();
        let a2 = AgentIdentity::derive(human, "agent-a").unwrap();
        let b = AgentIdentity::derive(human, "agent-b").unwrap();
        assert_eq!(a1.did(), a2.did()); // deterministic
        assert_ne!(a1.did(), b.did()); // scoped by name
        assert_ne!(
            AgentIdentity::derive(b"other-human", "agent-a")
                .unwrap()
                .did(),
            a1.did()
        ); // scoped by human key
        assert!(AgentIdentity::derive(human, "  ").is_err());
    }

    #[test]
    fn from_signing_key_bytes_is_deterministic() {
        // Same derived key bytes -> same did:key (bridge to HKDF agent derivation).
        let seed = [7u8; 32];
        let a = AgentIdentity::from_signing_key_bytes(&seed);
        let b = AgentIdentity::from_signing_key_bytes(&seed);
        assert_eq!(a.did(), b.did());
        assert!(a.did().starts_with("did:key:z6Mk"));
        // Slice form must agree with the array form.
        let c = AgentIdentity::from_signing_key_slice(&seed).unwrap();
        assert_eq!(c.did(), a.did());
        assert!(AgentIdentity::from_signing_key_slice(&[0u8; 16]).is_err());
    }

    #[test]
    fn pkcs8_pem_round_trips() {
        let id = AgentIdentity::generate().unwrap();
        let pem = id.to_pkcs8_pem().unwrap();
        assert!(pem.contains("BEGIN PRIVATE KEY"));
        let loaded = AgentIdentity::from_pkcs8_pem(&pem).unwrap();
        assert_eq!(loaded.did(), id.did());
    }

    #[test]
    fn parse_did_key_rejects_non_did_key() {
        assert!(parse_did_key("did:web:example.com").is_err());
        assert!(parse_did_key("did:key:zNOTvalidbase58!!").is_err());
        assert!(parse_did_key("garbage").is_err());
    }

    #[test]
    fn parse_did_key_rejects_valid_base58_wrong_multicodec() {
        // Valid base58 multibase, but not the Ed25519 multicodec/length.
        let bad = format!("did:key:z{}", bs58::encode([0x12u8, 0x00, 1, 2, 3]).into_string());
        assert!(parse_did_key(&bad).is_err());
    }

    #[test]
    fn identity_error_display_covers_variants() {
        assert!(IdentityError::KeyGen("x".into())
            .to_string()
            .contains("key generation"));
        assert!(IdentityError::Pkcs8("x".into())
            .to_string()
            .contains("PKCS#8"));
        assert!(            IdentityError::InvalidDid("x".into())
            .to_string()
            .contains("invalid did:key"));
        assert!(IdentityError::Proof("x".into())
            .to_string()
            .contains("DID proof"));
    }

    #[test]
    fn public_jwk_is_okp_ed25519() {
        let id = AgentIdentity::generate().unwrap();
        let jwk = id.public_jwk();
        assert_eq!(jwk["kty"], "OKP");
        assert_eq!(jwk["crv"], "Ed25519");
        assert_eq!(jwk["alg"], "EdDSA");
        assert_eq!(jwk["kid"], id.did());
        assert!(jwk["x"].as_str().unwrap().len() >= 43); // 32 bytes base64url-nopad
    }

    #[test]
    fn jwks_from_dids_collects_member_keys() {
        let a = AgentIdentity::generate().unwrap();
        let b = AgentIdentity::generate().unwrap();
        let jwks: serde_json::Value =
            serde_json::from_str(&jwks_from_dids([a.did().as_str(), b.did().as_str()]).unwrap())
                .unwrap();
        let keys = jwks["keys"].as_array().unwrap();
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0]["kid"], a.did());
        assert_eq!(keys[1]["kid"], b.did());
    }

    #[test]
    fn jwks_from_dids_rejects_bad_did() {
        assert!(jwks_from_dids(["did:web:nope"]).is_err());
    }
}
