// Copyright AGNTCY Contributors (https://github.com/agntcy)
// Copyright A2A Contributors (https://github.com/a2aproject)
// SPDX-License-Identifier: Apache-2.0

//! Shared timing for DID-JWTs.
//!
//! The config builders that turned DID material into SLIM's provider and
//! verifier configs left with the transport; what remains is the validity both
//! the minting and checking halves agree on.

use std::time::Duration;

/// Default DID-JWT validity (kept short; the DID design relies on TTL + allow-list
/// removal for revocation).
pub const DEFAULT_TOKEN_TTL: Duration = Duration::from_secs(300);
