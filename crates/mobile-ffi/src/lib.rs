//! The Rust-to-Swift/UniFFI bridge for Noura mobile.
//!
//! `mobile-ffi` adapts `app-core`'s `App` view state and commands into
//! owned, Swift-friendly records and a small object facade. It contains no
//! workspace logic: files, indexing, saving, search, plugins and settings
//! all run through `app-core` and `local-core` exactly as on desktop.

mod app;
mod editor_surface;
#[cfg(target_vendor = "apple")]
mod emoji;
mod fonts;
mod note_links;
mod notifier;
mod snapshot;
mod startup;
mod system;
mod types;

pub use app::{MobileApp, MobileTextDocument, MobileTypingSave};
pub use editor_surface::*;
pub use note_links::*;
pub use startup::*;
pub use types::*;

uniffi::setup_scaffolding!();
