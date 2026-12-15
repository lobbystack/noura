# Vercel agent-browser: the Windows Chrome spawner and snapshot references

Noura adapts two pieces of Vercel's agent-browser for each Orb's browser. The browser controller (ticket 26) takes the code that starts Chrome on Windows in a job object, with a list of the handles it may inherit. The browser tools (ticket 27) take the accessibility snapshot with references and the reference map behind it.

## Source

- Repository: https://github.com/vercel-labs/agent-browser
- Commit: `8e9f220d597179f9176e1b0c99f569fd2ef40f8e` (2026-12-11)
- License: Apache-2.0. `cli/Cargo.toml` declares `license = "Apache-2.0"`, and `LICENSE` at the repository root holds the license text with "Copyright 2025 Vercel Inc." No nearer license file covers `cli/src/native`.
- Notice: the repository has no `NOTICE` file.

## Browser controller

| Source | Destination | Changes |
|---|---|---|
| `cli/src/native/cdp/windows_process.rs`: `Child::spawn` (job object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, assigned at creation through `PROC_THREAD_ATTRIBUTE_JOB_LIST`; `PROC_THREAD_ATTRIBUTE_HANDLE_LIST`), `kill`, the `AttributeList` helper, `check`, `raw`, `owned`, `inheritable`, `wide` and `quoted` | `crates/orb-runtime/src/browser/windows.rs` | Creates Chrome's two debugging pipes, adds them to the inherited handles and names them with `--remote-debugging-io-pipes`. Standard error goes to `NUL` rather than a pipe. Leaves out agent-browser's private desktop for headless Chrome: on Windows Server 2025, Chrome's network service, which runs in a low-privilege AppContainer sandbox, couldn't start on a desktop created with the default access list, so no page loaded; without the desktop it starts with its sandbox on. Uses windows-sys 0.61, whose handles are pointers. `kill` and `wait` take `&self` so a waiter thread and the controller share the child, and `wait` takes no timeout; `try_wait` and the exit status are gone. Drop ends the job without waiting. The test of argument quoting is new; agent-browser's process tests, which start helper binaries, didn't come along. |

## Snapshot references

| Source | Destination | Changes |
|---|---|---|
| `cli/src/native/snapshot.rs`: `INTERACTIVE_ROLES`, `TABLE_CELL_ROLES`, `CONTENT_ROLES`, `ZERO_WIDTH_CHARS` and `normalize_snapshot_name`, `TreeNode` and its `label`, `build_tree_with_index` (static text joined and deduplicated), the reference pass of `assign_refs`, `render_tree` and its line format, `finish_snapshot`'s empty-page lines, `extract_ax_string`, `extract_ax_string_opt` and `extract_properties` | `crates/orb-runtime/src/browser/snapshot.rs` | Parses `Accessibility.getFullAXTree` with Noura's own serde types. Drops selectors, depth limits, URLs, control hints, modal dialog scoping, frames and their recursion, and the role and name counters (`nth`) a reference fell back on. Adds sensitive fields: a field's tag and attributes from `DOM.getDocument` decide it, its value and children stay out, and its line says it's hidden. Adds a cap in characters with a line that counts what it left out, and `interactive_only` keeps only actionable roles. |
| `cli/src/native/snapshot.rs`: the JavaScript of `scan_cursor_interactive_elements` and `cursor_info_from_value`'s kinds | `crates/orb-runtime/src/browser/snapshot.rs` (`CLICKABLE_SCAN`) and `page.rs` | Plain DOM calls without agent-browser's `DOM_ACCESS_JS` accessors, no hidden radio or checkbox detection, at most 500 elements, and backend node IDs read in parallel with a `JoinSet`. |
| `cli/src/native/element.rs`: `RefMap` (`durable_ref`, `remember_durable_ref`, `observe_document`, the retirement of a replaced document's references) and `parse_ref` | `crates/orb-runtime/src/browser/snapshot.rs` | Keyed by Noura's tab number and the document's loader rather than a CDP session and frame, without the back-forward cache. Each entry keeps the role, name and sensitivity the snapshot showed. A reference from a document that's gone answers stale rather than unknown. |
| `cli/src/native/element.rs`: `ensure_ref_document_current`, `stale_document_error`'s wording, `resolve_node_object_id`, and `snapshot.rs`'s `frame_loader` and `loader_replaced` check | `crates/orb-runtime/src/browser/page.rs` (`resolve`, `take_snapshot`) | Checks the main frame only. Adds a check that the element still has the role and name the model saw, so a page can't swap an approved click's target. Drops the fallback that finds an element again by role and name. |

`crates/orb-runtime/src/browser/snapshot.rs` names its source in its module comment and says what Noura changed. Noura wrote the rest of `page.rs`: the waits for loads and navigations, the click point and cover check, typing, picks, keys, scrolling, uploads, screenshots and their masks, and the sites.

Noura wrote the CDP client over the pipes (`crates/orb-runtime/src/browser/cdp.rs`), the Unix launcher and the rest of the controller without copying agent-browser's code. agent-browser drives Chrome over a WebSocket and a debugging port, which Noura doesn't open.

## Notice

`crates/orb-runtime/src/browser/windows.rs` and `crates/orb-runtime/src/browser/snapshot.rs` name their source in their module comments and say what Noura changed. `THIRD_PARTY_NOTICES.md` carries agent-browser's copyright line and points to the Apache-2.0 license text it already holds for OpenAI Codex.

Reviewed for the windows spawner on 2026-12-13 and for the snapshot references on 2026-12-14, for the owner's approval.
