//! One test binary for the crate's integration tests. Each module was
//! a test binary of its own, so `--test it <module>::` selects its tests.

mod device_names;
mod published_vectors;
mod run_blobs;
mod v2;
mod v2_fixture_hpke;
mod v2_fixtures;
