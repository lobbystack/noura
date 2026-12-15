//! The toolchain client (ADR 0011): Chrome for Testing, Python, uv and
//! Node, pinned per platform by one manifest that Noura signs, downloaded
//! on first use into a cache that every run on the device shares.
//!
//! - [`manifest`] defines the manifest and checks its signature.
//! - [`ToolchainClient`] holds the newest manifest, installs toolchains
//!   into `<app data>/toolchains/<id>/` and removes unused ones.
//! - [`smart_app_control`] names Windows' Smart App Control when it
//!   blocks a file a command loads.

pub mod chrome_update;
mod client;
pub mod manifest;
pub mod smart_app_control;
mod unpack;

pub use client::{
    ClientOptions, Clock, Installed, REFRESH_EVERY, Refresh, RunToolchains, SystemClock,
    ToolchainClient, ToolchainError, UNUSED_FOR, UsedToolchain, UsedToolchains,
};
pub use manifest::{ArchiveFormat, Manifest, ManifestError, Platform, Tool};

/// Where Noura publishes the manifest. Its signature sits beside it, with
/// `.minisig` added.
pub const MANIFEST_URL: &str =
    "https://github.com/lobbystack/noura/releases/download/toolchain-manifest/manifest.json";

/// The minisign public key that signs Noura's toolchain manifest: the
/// base64 line of the key's `.pub` file, starting with `RW`. The
/// `release` environment holds the private key; docs/releasing.md
/// explains how it was made. A build with `None` here verifies no
/// manifest, and every toolchain is unavailable in it.
pub const MANIFEST_PUBLIC_KEY: Option<&str> =
    Some("RWSdx/9L6aOKvQmsxLAZK4nXgsrYvwru/7zOa4xjtV7eOpPNkhrqa8OA");
