---
title: How Noura workspaces work
navLabel: How Workspaces Work
description: Learn how Noura stores your data in ordinary folders, separates local indexes from files, tracks identity across moves, and resolves external edits.
tab: getting-started
group: Start Here
order: 3
contentType: Conceptual
---

A Noura workspace is an ordinary folder on your computer with a manifest at `.noura/workspace.yaml`. Files on disk are always the source of truth. Every database index and cache stays outside the workspace, so Noura can rebuild them at any time.

## Files come first

Noura treats workspace files as canonical durable state. A save finishes only after the updated bytes reach disk, never because a cache or database row updated first.

- Every note, task, project, event, transcript, and chat lives in a regular file that you can read, back up, version in Git, or edit in another app.
- The workspace manifest stores no display name. Noura shows the folder’s name, so renaming the folder renames the workspace.
- You can delete Noura’s local SQLite search index at any time, and Noura rebuilds the exact same state from your files on the next open.

## What lives inside `.noura/`

Noura puts workspace-level metadata under `.noura/` so the root of your folder stays clean for your own content. Most items in `.noura/` remain local to the device, while a few folders sync across replicas.

| Path | Purpose | Syncs |
| --- | --- | --- |
| `.noura/workspace.yaml` | Workspace manifest (`id`, `format_version`, `created`, `updated`, `enabled_plugins`, `ignore`) | Local per replica (manifest changes merge via sync rules) |
| `.noura/settings/` | Workspace plugin settings such as `calendar.yaml` and `transcription.yaml`, plus `noura.yaml` | Yes |
| `.noura/grants/` and `.noura/approvals/` | Signed Orb grants and single tool-call approvals | Yes |
| `.noura/history/<object-id>/` | Snapshots kept when reconciling external edits on managed objects | No |
| `.noura/history/raw-<digest>/` | Snapshots kept when resolving note conflicts or external replacements | No |
| `.noura/trash/<timestamp>/` | Fallback trash folder when the system trash isn’t available | No |
| `.noura/chat-mutations/` | Temporary intent files used to recover in-progress chat writes after a crash | No |
| `.noura/undo/<run-id>/` | Backups for undoing AI runs (removed after 30 days, or oldest first past `500 MB`) | No |
| `.noura/sync/` | Per-device sync journals | No |
| `.noura/browser-storage/` | Storage journals used only by browser builds | No |

## What stays outside the workspace

Device-local state and secrets never belong inside your workspace folder. Noura keeps them in standard operating system directories instead.

- **App data directory**: under the platform local data folder for `org.noura.Noura`, Noura stores `workspaces/<workspace-id>/index.sqlite`, `preferences.json` (appearance, text size, line width, zoom, spell check, and sidebar preference), `recent-workspaces.json`, and device-local plugin settings under `plugin-settings/<plugin-id>.yaml` (for example, Dictation settings).
- **OS credential store**: provider API keys and secrets live in your operating system’s keychain or credential manager. Noura never hands raw credentials to plugins or writes them into workspace files, SQLite, or logs.

## Stable IDs survive moves and renames

Paths show where a file sits right now, never what it is permanently. Managed Markdown files carry a frontmatter `id` and `type` pair so Noura recognizes the object after you move or rename it.

```markdown
---
id: task_01k...
type: task
status: todo
priority: medium
due: 2026-09-04
created: 2026-08-27T18:00:00Z
updated: 2026-08-27T18:00:00Z
---
Summarize user-visible changes.
```

- IDs combine a lowercase type prefix, `_`, and a lowercase ULID.
- Moving or renaming a managed file inside Noura, in a file manager, or with Git keeps its `id`. Noura updates wiki links (`[[...]]`) pointing to that file and changes only each link target’s bytes.
- Plain Markdown files without `id` and `type` remain unmanaged until explicitly adopted.
- New objects default to capitalized plural folders (`Notes/`, `Tasks/`, `Projects/<title>/<title>.md`, `Meetings/<title>/`, `Calendars/`, `Events/`, and `Chats/`). If a lowercase folder such as `notes/` already exists, Noura writes into it instead of creating a duplicate folder.
- Backlinks and unlinked mentions come from the index, never from hidden fields written into your notes.

> [!TIP]
> If you turn off a plugin such as Tasks or Calendar, its files remain valid managed Markdown with all of their properties intact.

## Ignored files and hidden folders

Workspace scanners leave internal and build folders out of the file tree and search index by default. You can also exclude your own folders using `.gitignore` syntax.

- Noura always skips `.noura/`, `.git/`, every other file or folder starting with a dot, and top-level `node_modules/` and `target/` directories.
- Cloud-storage placeholders such as `.Note.md.icloud` are still recognized as undownloaded files rather than hidden dotfiles.
- Encrypted sync makes targeted exceptions for `.noura/settings/`, `.noura/grants/`, `.noura/approvals/`, `.agents/skills/`, and `.noura-domain` markers. Scanners still exclude those paths from workspace objects.
- Add extra `.gitignore` patterns in `Settings > Workspace` under **Ignored files** (for example, `drafts/`). They are saved under `ignore` in `.noura/workspace.yaml`.

## External edits and conflict handling

You can edit workspace files in any other editor while Noura is open. Noura watches the folder, checks content revisions (BLAKE3 hashes of file bytes), and avoids silent overwrites.

- **Non-overlapping edits**: when another app changes a different part of an open note, autosave merges that edit automatically while keeping untouched line endings, any byte-order mark, and whether the file ends with a newline.
- **Overlapping edits**: when another app changes the same lines you edited, autosave pauses and opens **Choose a version**. Compare **Your version** and **The file’s version**, then choose **Keep editing**, **Use the file’s version**, or **Use my version**. Noura saves a backup of the replaced version under `.noura/history/` first.
- **Malformed frontmatter**: invalid YAML or mismatched `id` and `type` values leave the file untouched on disk. The file still shows in raw search and opens as source with a notice so you can fix it.
- **Duplicate IDs**: if two files share the same `id`, Noura leaves both untouched and stops ID-addressed actions with `identity_conflict` until you resolve the duplicate.

## Next steps

Explore how files map to editing, search, and encrypted synchronization:

- [Search and files](/docs/guide/search-and-files/): manage files, ignore patterns, and filter search results.
- [Encrypted sync](/docs/guide/encrypted-sync/): share workspaces safely across devices and people.
- [Workspace format](/docs/developers/workspace-format/): read the complete technical specification.
