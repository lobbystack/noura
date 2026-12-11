//! One test binary for the crate's integration tests. Each module was
//! a test binary of its own, so `--test it <module>::` selects its tests.

mod published_vectors;
mod v2;
mod v2_fixture_hpke;
mod v2_fixtures;
