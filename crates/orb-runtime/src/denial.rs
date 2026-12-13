//! Whether a failed command looks like the sandbox refused it.
//!
//! Adapted from Codex's `is_likely_sandbox_denied` and
//! `is_likely_executor_managed_sandbox_denied` (`openai/codex` at
//! `55a27cd7`, `codex-rs/sandboxing/src/denial.rs`), Copyright 2025 OpenAI,
//! under the Apache License, Version 2.0. Noura changed it to take an exit
//! code, a signal and a flag in place of Codex's output type, to apply to
//! every sandbox backend, and to know Windows's wording. See
//! `docs/provenance/codex.md`.

/// Words in a command's output that suggest a denial: Codex's list, and
/// the two ways Windows says it.
const KEYWORDS: [&str; 9] = [
    "operation not permitted",
    "permission denied",
    "read-only file system",
    "seccomp",
    "sandbox",
    "landlock",
    "failed to write file",
    "access is denied",
    "unauthorizedaccessexception",
];

/// Exit codes that mean a usage error or a missing program, not a denial.
const NOT_DENIALS: [i32; 3] = [2, 126, 127];

/// Whether `text` holds one of the denial words.
pub(crate) fn mentions_denial(text: &[u8]) -> bool {
    let lower = String::from_utf8_lossy(text).to_lowercase();
    KEYWORDS.iter().any(|keyword| lower.contains(keyword))
}

/// Codex's guess: never for a success or without a sandbox; yes when the
/// output names a denial; no for the usage and missing-program codes; yes
/// for a process that seccomp killed with SIGSYS.
pub(crate) fn likely_denied(
    sandboxed: bool,
    code: Option<i32>,
    signal: Option<i32>,
    output_mentions_denial: bool,
) -> bool {
    if !sandboxed || code == Some(0) {
        return false;
    }
    if output_mentions_denial {
        return true;
    }
    if code.is_some_and(|code| NOT_DENIALS.contains(&code)) {
        return false;
    }
    #[cfg(target_os = "linux")]
    if signal == Some(libc::SIGSYS) || code == Some(128 + libc::SIGSYS) {
        return true;
    }
    let _ = signal;
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denials_need_a_sandbox_and_a_failure() {
        assert!(likely_denied(true, Some(1), None, true));
        assert!(!likely_denied(false, Some(1), None, true));
        assert!(!likely_denied(true, Some(0), None, true));
        assert!(!likely_denied(true, Some(127), None, false));
        assert!(!likely_denied(true, Some(1), None, false));
        assert!(mentions_denial(b"touch: /x: Operation not permitted\n"));
    }
}
