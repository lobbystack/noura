# Codex: the command sandbox's denial guess

The Orb runtime guesses whether the sandbox refused a failed command with Codex's rule, adapted into `crates/orb-runtime`. This record lists the source path and what changed.

## Source

- Repository: https://github.com/openai/codex
- Commit: `55a27cd7bb29b03128eb143a9a3c9c59e1555ce7`
- License: Apache-2.0. `codex-rs/sandboxing/Cargo.toml` takes its license from the workspace, and `codex-rs/Cargo.toml` declares `license = "Apache-2.0"`. `LICENSE` at the repository root holds the license text, and no nearer license file covers `codex-rs/sandboxing`.
- Notice: `NOTICE` at the repository root reads "OpenAI Codex, Copyright 2025 OpenAI" and credits Ratatui for code Noura didn't take.

## Code adapted

| Source | Destination | Changes |
|---|---|---|
| `codex-rs/sandboxing/src/denial.rs`: `is_likely_sandbox_denied` and `is_likely_executor_managed_sandbox_denied`, with their seven denial keywords and the exit codes 2, 126 and 127 | `crates/orb-runtime/src/denial.rs` | Takes the exit code, the signal, and whether the output named a denial, instead of Codex's `ExecToolCallOutput`. The runtime scans each output chunk as it arrives rather than the whole output at the end. Seccomp's SIGSYS counts on Linux as a signal or as exit code 159. Applies to every sandbox backend rather than per Codex sandbox type. Adds Windows's "access is denied" and `UnauthorizedAccessException` to the keywords. |

## Not taken

The `Sandbox` trait in `crates/orb-runtime/src/sandbox.rs` follows the process calls of Codex's `exec-server` (start, read after a sequence number with a byte cap, write to standard input, terminate), as ADR 0011 asks. Noura wrote the trait, its output log and its process handling without copying `exec-server`'s code. Codex's Seatbelt and bubblewrap code didn't come along either: `mxc-sdk` passed every policy test on macOS and Linux, so the runtime uses it.

## Notice

The adapted file names its source in its module comment. `THIRD_PARTY_NOTICES.md` carries Codex's notice and points to its Apache-2.0 license.

Reviewed by the implementing agent on 2026-12-12 for the owner's approval.
