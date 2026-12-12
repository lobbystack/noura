//! Key envelopes for Noura's end-to-end encrypted sync: device keys, cards,
//! enrollment proofs, account chain links and X-Wing key envelopes
//! (docs/workspace-format/sync-v2.md). The crate performs no I/O and runs on
//! native clients and inside WebAssembly.
//!
//! Managed synchronization stays end-to-end encrypted. This crate only produces
//! and consumes signed ciphertext envelopes and never logs key material.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod v2;
