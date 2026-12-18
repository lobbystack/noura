---
title: How Noura workspaces work
navLabel: How Workspaces Work
description: How Noura stores data in ordinary folders, separates local indexes from files, tracks identity across moves, and handles external edits.
tab: getting-started
group: Start Here
order: 4
contentType: Conceptual
---

A Noura workspace is an ordinary folder on your computer with a manifest at `.noura/workspace.yaml`. Files on disk are the source of truth. Every database index and cache stays outside the workspace, so Noura can rebuild them whenever needed.

## Files come first

A save finishes only after the updated bytes reach disk, not when a cache or database row updates first. Every note, task, project, event, transcript, and chat sits in a regular file you can read, back up, version in Git, or edit in another app.

The manifest doesn’t store a display name. Noura uses the folder’s name, so renaming the folder renames the workspace. If you delete the local SQLite search index, Noura rebuilds the same state from your files the next time you open the folder.

## What lives inside `.noura/`

Workspace metadata goes under `.noura/`, keeping the root of your folder clean for your own files. Most entries stay local to your device; a few folders sync across devices.

| Path | Purpose | Syncs |
| --- | --- | --- |
| `.noura/workspace.yaml` | Workspace manifest (`id`, `format_version`, `created`, `updated`, `enabled_plugins`, `ignore`) | Local per replica (manifest changes merge via sync rules) |
| `.noura/settings/` | Workspace plugin settings such as `calendar.yaml` and `transcription.yaml`, plus `noura.yaml` | Yes |
| `.noura/grants/` and `.noura/approvals/` | Signed Orb grants and single tool-call approvals | Yes |
| `.noura/history/<object-id>/` | Snapshots kept when reconciling external edits on managed objects | No |
| `.noura/history/raw-<digest>/` | Snapshots kept when resolving note conflicts or external replacements | No |
| `.noura/trash/<timestamp>/` | Fallback trash folder when the system trash isn’t available | No |
| `.noura/chat-mutations/` | Temporary intent files for recovering in-progress chat writes after a crash | No |
| `.noura/undo/<run-id>/` | Backups for undoing AI runs (removed after 30 days, or oldest first past `500 MB`) | No |
| `.noura/sync/` | Per-device sync journals | No |
| `.noura/browser-storage/` | Storage journals used only by browser builds | No |

## What stays outside the workspace

Device-local state and secrets stay out of your workspace folder and go in standard operating system directories instead.

In the platform local data folder for `org.noura.Noura`, Noura keeps `workspaces/<workspace-id>/index.sqlite`, `preferences.json` (appearance, text size, line width, zoom, spell check, and sidebar state), `recent-workspaces.json`, and device-local plugin settings under `plugin-settings/<plugin-id>.yaml` (for example, Dictation settings).

Provider API keys and other secrets live in your operating system’s keychain or credential manager. Noura never gives raw credentials to plugins or writes them to workspace files, SQLite, or logs.

## Stable IDs survive moves and renames

A file’s path only says where it sits right now. Managed Markdown files include `id` and `type` in their frontmatter so Noura still recognizes them after you move or rename them.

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

- Each `id` combines a lowercase type prefix, `_`, and a lowercase ULID.
- Move or rename a managed file in Noura, in your file manager, or with Git, and its `id` stays the same. Noura updates wiki links (`[[...]]`) that point to it and leaves the rest of each file byte-for-byte unchanged.
- Plain Markdown files without `id` and `type` stay unmanaged until you adopt them.
- New objects go into capitalized plural folders by default (`Notes/`, `Tasks/`, `Projects/<title>/<title>.md`, `Meetings/<title>/`, `Calendars/`, `Events/`, and `Chats/`). If a lowercase folder like `notes/` already exists, Noura uses it instead of creating a duplicate.
- Backlinks and unlinked mentions come from the search index, not from hidden fields in your notes.

> [!TIP] Turning off a plugin like Tasks or Calendar leaves its files valid managed Markdown with all of their properties intact.

## Ignored files and hidden folders

Noura leaves internal and build folders out of the file tree and search index by default. You can exclude more folders with `.gitignore` syntax.

- Noura skips `.noura/`, `.git/`, every other file or folder starting with a dot, and top-level `node_modules/` and `target/` directories.
- Cloud-storage placeholders like `.Note.md.icloud` still show up as undownloaded files instead of being skipped as dotfiles.
- Encrypted sync makes exceptions for `.noura/settings/`, `.noura/grants/`, `.noura/approvals/`, `.agents/skills/`, and `.noura-domain` markers. Scanners still leave those paths out of workspace objects.
- Add extra `.gitignore` patterns in `Settings > Workspace` under **Ignored files** (for example, `drafts/`). Noura saves them under `ignore` in `.noura/workspace.yaml`.

## External edits and conflict handling

You can edit workspace files in another app while Noura is open. Noura watches the folder and checks content revisions (BLAKE3 hashes of file bytes) so it won’t overwrite changes silently.

When another app edits a different part of an open note, autosave merges the change automatically and preserves untouched line endings, any byte-order mark, and whether the file ends with a newline.

When another app edits the same lines you changed, autosave pauses and opens **Choose a version**. Compare **Your version** and **The file’s version**, then pick **Keep editing**, **Use the file’s version**, or **Use my version**. Before replacing anything, Noura saves a backup of the replaced version under `.noura/history/`.

If frontmatter has invalid YAML or mismatched `id` and `type` values, Noura leaves the file untouched on disk. It still shows up in raw search and opens as source with a notice so you can fix it.

If two files share the same `id`, Noura leaves both untouched and stops actions that look up objects by ID with `identity_conflict` until you resolve the duplicate.

## Next steps

- [Files and search](/docs/guide/files-and-search/): manage files, ignore patterns, and filter search results.
- [Encrypted sync](/docs/guide/encrypted-sync/): share workspaces across devices and people.
- [Workspace format](/docs/reference/workspace-format/): the full workspace format specification.
