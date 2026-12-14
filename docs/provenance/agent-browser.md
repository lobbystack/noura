# Vercel agent-browser: the Windows Chrome spawner

Noura adapts one piece of Vercel's agent-browser for the Orb browser controller (ticket 26): the code that starts Chrome on Windows in a job object, with a list of the handles it may inherit. Ticket 27 adds the snapshot references to this record when it ports them.

## Source

- Repository: https://github.com/vercel-labs/agent-browser
- Commit: `8e9f220d597179f9176e1b0c99f569fd2ef40f8e` (2026-12-11)
- License: Apache-2.0. `cli/Cargo.toml` declares `license = "Apache-2.0"`, and `LICENSE` at the repository root holds the license text with "Copyright 2025 Vercel Inc." No nearer license file covers `cli/src/native`.
- Notice: the repository has no `NOTICE` file.

## Browser controller

| Source | Destination | Changes |
|---|---|---|
| `cli/src/native/cdp/windows_process.rs`: `Child::spawn` (job object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, assigned at creation through `PROC_THREAD_ATTRIBUTE_JOB_LIST`; `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`), `kill`, the `AttributeList` helper, `check`, `raw`, `owned`, `inheritable`, `wide` and `quoted` | `crates/orb-runtime/src/browser/windows.rs` | Creates Chrome's two debugging pipes, adds them to the inherited handles and names them with `--remote-debugging-io-pipes`. Standard error goes to `NUL` rather than a pipe. Leaves out agent-browser's private desktop for headless Chrome: on Windows Server 2025, Chrome's network service, which runs in a low-privilege AppContainer sandbox, couldn't start on a desktop created with the default access list, so no page loaded; without the desktop it starts with its sandbox on. Uses windows-sys 0.61, whose handles are pointers. `kill` and `wait` take `&self` so a waiter thread and the controller share the child, and `wait` takes no timeout; `try_wait` and the exit status are gone. Drop ends the job without waiting. The test of argument quoting is new; agent-browser's process tests, which start helper binaries, didn't come along. |

Noura wrote the CDP client over the pipes (`crates/orb-runtime/src/browser/cdp.rs`), the Unix launcher and the rest of the controller without copying agent-browser's code. agent-browser drives Chrome over a WebSocket and a debugging port, which Noura doesn't open.

## Notice

`crates/orb-runtime/src/browser/windows.rs` names its source in its module comment and says what Noura changed. `THIRD_PARTY_NOTICES.md` carries agent-browser's copyright line and points to the Apache-2.0 license text it already holds for OpenAI Codex.

Reviewed by the implementing agent on 2026-12-13 for the owner's approval.
