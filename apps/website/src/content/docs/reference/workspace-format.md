---
title: Workspace Format
navLabel: Workspace Format
description: Overview of the file-backed v1 workspace layout, managed Markdown, metadata folders, and sync protocol v2.
tab: reference
group: Reference & Help
order: 1
contentType: Reference
---

A Noura workspace is an ordinary folder containing `.noura/workspace.yaml`. Markdown files with valid managed frontmatter become typed workspace objects; every other file remains a normal file that external editors, Git, and scripts can modify freely. `crates/workspace-format` is the single authoritative parser and canonical serializer, verified against shared fixtures.

## Workspace manifest

`.noura/workspace.yaml` holds workspace identity and enabled modules, keeping the workspace root reserved for your content.

```yaml
id: workspace_01k00000000000000000000000
format_version: 1
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
enabled_plugins:
  - calendar
  - dictation
  - projects
  - tasks
  - transcription
ignore: []
```

A workspace takes its display name from its folder name, so renaming the folder renames the workspace. `enabled_plugins` holds sorted, deduplicated lowercase identifiers (at most 64 characters). Unknown IDs are preserved for forward compatibility. The IDs `folders`, `notes`, and `sync` are reserved for built-in parts of Noura; `sync` enables encrypted sync for that replica, and no plugin may declare any of those three names.

## Managed Markdown and object envelope

Any Markdown file with valid `id` and `type` frontmatter keys is classified as a managed object. IDs combine the lowercase type prefix, `_`, and a lowercase ULID. Timestamps use RFC 3339 UTC; date fields use `YYYY-MM-DD` for all-day values or RFC 3339 with an explicit offset for timed events.

```markdown
---
id: task_01k00000000000000000000000
type: task
status: todo
priority: medium
project: '[[Release 0.3]]'
due: 2026-09-04
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---

Summarize user-visible changes.
```

An object’s title is its filename without `.md`, except chats, which keep a `title` frontmatter key. When a file has no `id`, it stays unmanaged until adopted. Files with malformed frontmatter stay untouched and searchable as raw text; duplicate IDs stay untouched and halt ID-addressed mutations with `identity_conflict` until resolved.

When saving over an existing file, Noura rewrites only what changed. Unchanged frontmatter keeps its exact bytes and comments, and unchanged bodies keep their bytes and line endings. Byte-order marks and missing trailing newlines stay preserved too. When a registered type’s properties change, its frontmatter serializes in schema order followed by unknown keys sorted alphabetically.

New objects default to pluralized capitalized folders such as `Notes/Title.md` or `Tasks/Title.md` (Projects use `Projects/Title/Title.md`). Sanitizers strip path separators, control characters, leading or trailing dots, and characters forbidden on macOS or Windows, cap names at 200 characters, and append `_` to Windows device names such as `CON` or `NUL`.

## Links, revisions, and metadata

Wiki links use `[[Title]]`, `[[Folder/Title]]`, `[[Title#Heading|label]]`, `[[Title#^block]]`, and `![[Title]]` embeds, both in note bodies and in property values. Moving or renaming an object updates incoming links by matching its stable ID even when renamed outside Noura. Backlinks come solely from the derived SQLite index; unlinked mentions read at most 1,000 files and return at most 200 matches.

Every mutation checks the BLAKE3 hash of the current file bytes as the content revision, preventing silent overwrites of external edits.

| Path | Syncs | Purpose |
| --- | --- | --- |
| `.noura/workspace.yaml` | Local | Workspace ID, format version, `enabled_plugins`, and `ignore`. |
| `.noura/settings/<plugin-id>.yaml` | Yes | Workspace-scoped plugin settings (and kernel `noura.yaml`). |
| `.noura/grants/` and `.noura/approvals/` | Yes | Signed Orb grants and per-call approval records. |
| `.noura/history/` | No | Displaced Markdown and raw-editor snapshots from conflict recovery. |
| `.noura/chat-mutations/` | No | Two-file atomic write intents for chat updates. |
| `.noura/undo/<run-id>/` | No | Local undo copies pruned after 30 days or above `500 MB`. |
| `.noura/sync/<device-id>/` | No | Per-device sync journal state. |
| `.noura/trash/` | No | Fallback trash when OS trash is unavailable. |
| `.agents/skills/<name>/` | Yes | Agent skill folders validated by `SKILL.md` and BLAKE3 hashes. |
| `.noura-domain` | Yes | Marker file declaring a restricted sync domain root. |

SQLite search indexes, locks, provider settings, and OS credentials never live inside the workspace folder.

## Chats, skills, and Orbs

Chats live at `Chats/<slug>--<short-id>/chat.md`, with messages stored beneath `messages/YYYY-MM-DD/chat-message_<ulid>.md`. Ephemeral chats carry `retention: ephemeral` and `retention_days: 30` and move to trash when unchanged and expired; permanent chats set `retention: permanent`.

Skills live in `.agents/skills/<name>/` with a `SKILL.md` declaring `name` and `description`. Each skill folder is hashed with BLAKE3 (excluding `.DS_Store`, `Thumbs.db`, and `desktop.ini`; symlinks, over 500 files, or over `20 MiB` are blocked) and tracked in `.noura/settings/noura.yaml`. Any change arriving locally or via sync disables that skill until you review and re-enable it.

Orbs live under `Orbs/<title>/<title>.md` (`type: orb`) beside `Memory.md`, `Heartbeat.md`, and `Runs/YYYY-MM-DD/orb-run_<ulid>.md`.

## Encrypted sync protocol v2

Sync protocol v2 was signed off on 2026-10-21 and replaces the unsupported legacy v1 protocol with no migration path. Every request and response body stays at or below `1 MiB`, and ciphertexts use Padmé padding so exact plaintext sizes stay hidden.

| Purpose | Primitive | Crate |
| --- | --- | --- |
| Signatures | Ed25519 (`verify_strict`) | `ed25519-dalek` |
| Key wrapping | HPKE base mode with X-Wing (ML-KEM-768 + X25519), HKDF-SHA256, ChaCha20Poly1305 | `hpke` |
| Record encryption | XChaCha20-Poly1305 (24-byte random nonce) | `chacha20poly1305` |
| Attachment encryption | STREAM (`StreamBE32`) over XChaCha20-Poly1305 | `aead-stream` |
| Hashing and KDF | BLAKE3 (`hash`, `keyed_hash`, `derive_key`) | `blake3` |
| Live text bodies | `yrs` update format v1 (with surrogate-pair patch) | `yrs` |

The server stores ciphertext, random `rid` identifiers, cleartext delete flags, padded lengths, membership policy records, and routing metadata, never object types, filenames, or plaintext bodies. Clients detect dropped, reordered, replayed, or forked records and rollbacks.

Read the complete specifications in [docs/workspace-format/v1.md](https://github.com/lobbystack/noura/blob/main/docs/workspace-format/v1.md) and [docs/workspace-format/sync-v2.md](https://github.com/lobbystack/noura/blob/main/docs/workspace-format/sync-v2.md), plus the shared test vectors in [docs/workspace-format/fixtures/](https://github.com/lobbystack/noura/tree/main/docs/workspace-format/fixtures).
