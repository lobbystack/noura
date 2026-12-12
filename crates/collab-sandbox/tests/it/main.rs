//! One test binary for the crate's integration tests. Each module was
//! a test binary of its own, so `--test it <module>::` selects its tests.
//! `fuzz` and `limits` keep binaries of their own: each installs the
//! allocator of `support/direct.rs` and measures the process's memory,
//! which other tests in the process would disturb.

#[path = "../support/mod.rs"]
mod support;

mod budget;
mod editor;
mod fixtures;
mod lineage;
