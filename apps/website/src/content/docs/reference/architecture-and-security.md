---
title: Architecture and Security
navLabel: Architecture & Security
description: How Noura separates core crates, sandboxed plugins, AI runtimes, and encrypted sync, plus its threat model.
tab: reference
group: Reference & Help
order: 2
contentType: Conceptual
---

Noura keeps files on disk as the only canonical state, treats SQLite strictly as a rebuildable cache, and places workflows inside sandboxed WebAssembly plugins whenever possible. Local features never depend on cloud services, and every adapter (desktop UI, plugins, and MCP) routes through shared Rust services.

## Crate boundaries

Each workspace crate owns one explicit responsibility so UI code never carries business logic and sync servers never touch plaintext.

| Crate | Responsibility |
| --- | --- |
| `workspace-format` | Platform-independent parsing, validation, and canonical serialization with zero I/O or DB dependencies. |
| `local-core` | Safe path resolution, atomic writes, SQLite FTS index, watching, reconciliation, OS credentials, and egress proxy. |
| `app-core` | Product behavior, plugin service, and UI-independent view state. |
| `app-ui` | egui screens and widget kit rendering plugin view trees through `app-core`. |
| `editor-core` | Markdown buffer, parsing, and reveal rules decoupled from UI; delegates live text notes to `collab-sandbox`. |
| `speech` | Audio capture, local speech-to-text trait, model downloads, and pasting into other apps. |
| `orb-runtime` | Per-run scratch folders, sandbox policy, OS sandbox wrapper, and toolchain probes for Orb commands. |
| `plugin-host` / `plugin-sdk` | Wasmtime runtime enforcing capabilities, plus WIT definitions and Rust author SDK. |
| `collab-sandbox` | Wasmtime sandbox validating remote `yrs` updates before they reach the editor or disk. |
| `mcp-server` | Stdio MCP adapter wrapping `app-core` services without duplicating business rules. |
| `sync-protocol` / `sync-key-envelope` | Wire encoding, Ed25519 verification, device chains, and X-Wing key envelopes. |
| `sync-server` / `sync-store` | HTTP API, accounts, rate limits, blob uploads, shared store traits, and SQLite/PostgreSQL backends. |

## Kernel or plugin

First-party features (`ai`, `calendar`, `dictation`, `projects`, `tasks`, and `transcription` under `crates/plugins/`) build to WebAssembly against the same `noura:plugin` boundary as third-party plugins. New features take the earliest lane that fits:

1. Build as a plugin on existing `noura:plugin` interfaces (`tasks`, `projects`, `calendar`).
2. Add a capability-gated WIT interface so the feature stays in a plugin (`events` for `transcription`).
3. Put only the privileged engine in a UI-free kernel crate behind a capability (`crates/speech` serving `dictation` and `transcription`).
4. Add core kernel code only for parts the sandbox fundamentally can’t provide, documented with an ADR.

Six requirements force code into the kernel:

- OS hardware or desktop integration, including the microphone, GPU, global shortcuts, menu bar, and notifications.
- Native libraries that can’t compile to the plugin sandbox.
- Work exceeding `1s` per call or running continuously between calls.
- Secrets and security limits that a plugin mustn’t lift for itself.
- Device-scoped state that must answer while a plugin is off in the open workspace.
- Synchronous work inside a UI frame or keystroke handler.

## Local durability and credential profiles

Durable mutations write to a sibling temp file, fsync the file and parent directory, and only then update SQLite. Rebuilds populate `index.sqlite.next` and copy pages into `index.sqlite` inside one transaction via SQLite’s backup API so concurrent processes such as `noura-mcp` never see a mismatched write-ahead log. Chat updates stage two-file intents in `.noura/chat-mutations/`, and deletes move to the OS trash with `.noura/trash/` as fallback.

Each app data folder maintains a `profile.json` holding a stable 26-character base32 profile ID. `local-core` builds OS credential service names as `org.noura.sync.v2.<id>` and `org.noura.ai.<id>`, isolating copied or separate profiles so signing out clears only that profile’s items.

## Trust boundaries and threat model

Noura treats workspace files, frontmatter, web results, AI outputs, plugin payloads, and MCP arguments as untrusted input. Out of scope: malware running as your OS user, someone using your unlocked machine, and local resource exhaustion.

| Boundary | Shipped control |
| --- | --- |
| Secrets | Stored in OS credential stores under profile-scoped service names; never passed to plugins, workspace files, SQLite, or logs. |
| Workspace files | Rejects traversal, absolute paths, symlinks on mutation paths, `.noura` writes from plugins or MCP, and `AGENTS.md` / `.agents` object writes; uses BLAKE3 expected revisions. |
| Plugins | Wasmtime sandbox (`256 MiB`, `1s` CPU / `120s` wall), WASI traps, per-device approvals stored outside workspace files, HTTPS host allowlists. |
| AI providers | HTTPS endpoints (or loopback HTTP), keys injected only at request time, fixed error messages returned to plugins. |
| Web access | HTTPS only, blocks private/loopback/metadata IPs on every lookup and redirect, `5 MiB` response limit, no browser cookies or history. |
| Orbs and tainted runs | Signed device grants pin Orb capabilities; untrusted content taints runs so exfiltration-risk calls ask for confirmation; budgets stop runaway runs (50 answers, 30 min or 2 hr triggered, 3 consecutive denials). |
| Code sandbox | OS sandbox (Seatbelt, bubblewrap, or Windows containers) on staged copy-on-write folders, plus per-command local egress proxy checking hosts and IPs. |
| Live collaboration | Remote `yrs` updates pass through `collab-sandbox` before touching the editor or disk. |
| Updates | Signed with Noura’s minisign key before installation. |
| Sync and run leases | End-to-end encrypted with X-Wing + XChaCha20-Poly1305; opaque run leases expire after `45s` without renewal, and run blobs expire 24 hours after lease close. |

## Known limitations

Current builds have documented limits you should understand when assessing risk:

- Prompt injection: no language model reliably refuses hostile instructions. Approval classes, tainted-run checks, signed grants, sandboxing, and undo logs bound damage, and workspace-text matching is heuristic over plaintext.
- Local symlink races: mutation paths check symlinks before writing, though another local process could race a parent folder swap.
- Linux Secret Service: copying your home directory copies sync keys stored in Secret Service; treat a copy like a live device and revoke it if exposed.
- Browser-served share pages: the sync server serves share-link and invitation web code, so a compromised server could tamper with browser-opened share keys.
- Recovery kits: anyone holding a recovery kit and its secret can read synced data until that recovery identity is revoked.

For full architecture notes, read [docs/architecture/](https://github.com/lobbystack/noura/tree/main/docs/architecture). To review every shipped and planned boundary or report a vulnerability, see [docs/security/threat-model.md](https://github.com/lobbystack/noura/blob/main/docs/security/threat-model.md) and [SECURITY.md](https://github.com/lobbystack/noura/blob/main/SECURITY.md).
