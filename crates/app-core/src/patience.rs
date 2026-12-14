//! How long a test waits before it calls something hung, on the machine
//! it runs on.

use std::{sync::OnceLock, time::Duration};

/// `base`, scaled by the whole number in `NOURA_TEST_PATIENCE`, which CI
/// sets on runners several times slower than a developer's computer. The
/// factor is read once per process and is 1 when the variable is unset or
/// not a number of at least 1.
///
/// Scale only a deadline after which a test gives up waiting. A limit the
/// test checks, such as how soon a pull ends after a commit, stays as it
/// is: scaling it would hide the slowness it is there to catch.
pub fn patience(base: Duration) -> Duration {
    static FACTOR: OnceLock<u32> = OnceLock::new();
    let factor = *FACTOR.get_or_init(|| {
        std::env::var("NOURA_TEST_PATIENCE")
            .ok()
            .and_then(|value| value.trim().parse().ok())
            .filter(|factor| *factor >= 1)
            .unwrap_or(1)
    });
    base.saturating_mul(factor)
}
