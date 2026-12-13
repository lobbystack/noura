# OpenAI Codex: the command sandbox's denial guess, AGENTS.md discovery, the skills catalog and the compaction prompt

Noura takes four pieces of OpenAI Codex: the Orb runtime's guess whether the sandbox refused a failed command, the rules that find nested `AGENTS.md` files, the wording of the skills catalog, and the compaction prompt with its summary prefix, which Noura copies unmodified. This record lists each source path and what changed.

## Source

- Repository: https://github.com/openai/codex
- Commits: `55a27cd7bb29b03128eb143a9a3c9c59e1555ce7` for the denial guess, `3960d8f55ab87301d1a3875e97e85638d89e9665` for `AGENTS.md` discovery and the skills catalog
- License: Apache-2.0. `codex-rs/Cargo.toml` declares `license = "Apache-2.0"` for the workspace's crates, and `LICENSE` at the repository root holds the license text. No nearer license file covers `codex-rs/sandboxing`, `codex-rs/core` or `codex-rs/ext/skills`.
- Notice: `NOTICE` at the repository root reads "OpenAI Codex, Copyright 2025 OpenAI" and credits Ratatui for code Noura didn't take.

## Command sandbox, at `55a27cd7`

| Source | Destination | Changes |
|---|---|---|
| `codex-rs/sandboxing/src/denial.rs`: `is_likely_sandbox_denied` and `is_likely_executor_managed_sandbox_denied`, with their seven denial keywords and the exit codes 2, 126 and 127 | `crates/orb-runtime/src/denial.rs` | Takes the exit code, the signal, and whether the output named a denial, instead of Codex's `ExecToolCallOutput`. The runtime scans each output chunk as it arrives rather than the whole output at the end. Seccomp's SIGSYS counts on Linux as a signal or as exit code 159. Applies to every sandbox backend rather than per Codex sandbox type. Adds Windows's "access is denied" and `UnauthorizedAccessException` to the keywords. |

The `Sandbox` trait in `crates/orb-runtime/src/sandbox.rs` follows the process calls of Codex's `exec-server` (start, read after a sequence number with a byte cap, write to standard input, terminate), as ADR 0011 asks. Noura wrote the trait, its output log and its process handling without copying `exec-server`'s code. Codex's Seatbelt and bubblewrap code didn't come along either: `mxc-sdk` passed every policy test on macOS and Linux, so the runtime uses it.

## AGENTS.md and skills, at `3960d8f5`

| Source | Destination | Changes |
|---|---|---|
| `codex-rs/core/src/agents_md.rs`: the discovery rules. A global file comes first, then one file per folder from the project root down to the working folder, root first. `AGENTS.override.md` wins over `AGENTS.md` at its level. The files stop at `project_doc_max_bytes`, 32 KiB by default. | `crates/app-core/src/ai/agents_md.rs` | The rules only, rewritten. The global file lives in Noura's app data, not `~/.codex`. The workspace's top is the root, with no root markers. Noura cuts the first file that doesn't fit, ends it with a note and leaves the files after it out, where Codex cuts at the byte budget. Noura reads through `local-core`'s checked read, which refuses symlinks, while Codex follows them. |
| `codex-rs/ext/skills/src/catalog_prompt.rs`: the intro sentence, "A skill is a set of local instructions to follow that is stored in a `SKILL.md` file. Below is the list of skills that can be used. Each entry includes a name, description, and file path.", and the entry line `- <name>: <description> (file: <path>)` | `crates/app-core/src/ai/prompt.rs`, `skills_section` | The intro is the `HostAliases` wording with paths. One sentence replaces Codex's usage rules: read the whole `SKILL.md` with `noura__read` before acting, resolve its paths from its folder, and read only what the task needs. Skills list in name order. |

## Compaction prompt and summary prefix

Commit `3960d8f55ab87301d1a3875e97e85638d89e9665`. No nearer license file covers `codex-rs/prompts`.

| Source | Destination | Changes |
|---|---|---|
| `codex-rs/prompts/templates/compact/prompt.md` | `crates/app-core/src/ai/compact/prompt.md` | None. SHA-256 `ab0c334d4faca17e3afbb9b16967c1b2fdcc7242a9a0880af57949fa236d6d07`. |
| `codex-rs/prompts/templates/compact/summary_prefix.md` | `crates/app-core/src/ai/compact/summary_prefix.md` | None. SHA-256 `e9b088e794a6bb9082ac053fcc760bd818d7e720ee4bcdc72c6e480de7b7cb0e`. |

`crates/app-core/src/ai/compact.rs` includes both files with `include_str!`. It puts the prefix and a line break before each summary, as `codex-rs/core/src/compact.rs` does, and keeps the newest messages up to 20,000 tokens, Codex's `COMPACT_USER_MESSAGE_MAX_TOKENS`. Noura wrote that code in Rust without copying Codex's. It keeps the newest messages of every kind, where Codex keeps your newest messages, and leaves out Codex's remote compaction and its model fallback.

## Notice

Each adapted file names its source in its module comment, and the two copied prompt files keep their text unchanged. `THIRD_PARTY_NOTICES.md` carries Codex's notice and the Apache-2.0 license text.

Reviewed by the implementing agent on 2026-12-12 for the owner's approval. The compaction rows were added on 2026-12-13.
