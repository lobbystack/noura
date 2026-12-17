# Local core architecture

`crates/local-core` owns the durable workspace boundary. The desktop app, through `crates/app-core`, and the standalone Model Context Protocol (MCP) server call the same services.

```text
WorkspaceEngine
├── safe path resolver and cross-process lock
├── Markdown parser and canonical serializer
├── atomic writer and trash
├── SQLite full-text search derived index
├── scanner and rebuild path
├── watcher, self-write journal, and reconciliation
├── run activity log, undo copies, and Undo run
├── write-back of commands' changes from a run's stage
└── provider configuration and OS credential store
```

## Source layout

`engine.rs` defines `WorkspaceEngine` and opens or creates a workspace. Each domain adds its methods in its own `impl WorkspaceEngine` block under `src/engine/`:

| Module | Contents |
| --- | --- |
| `objects.rs` | Create, adopt, read, update, move, and delete managed objects |
| `raw_markdown.rs` | Markdown and text files saved as raw text, with draft merges and conflict resolution |
| `chats.rs`, `chat_journal.rs` | Chats, messages, and the two-file mutation journal |
| `files.rs`, `copy.rs`, `trash.rs` | Folders, ordinary files, PDFs, local assets, copies, and deletes |
| `search.rs` | Object queries, full-text search, and the calendar |
| `manifest.rs` | `.noura/workspace.yaml` |
| `scan.rs`, `reconcile.rs` | Workspace walks, index rebuilds, and external-change reconciliation |
| `durable.rs` | Path normalization, atomic writes, and fsync helpers |
| `activity.rs` | Run records' activity log, undo copies, Undo run, and their retention |
| `agent_writes.rs` | The paths a run's file tools may not write, and their revision-checked text writes |
| `stage.rs` | What a run's stage holds, and the write-back of commands' changes from it |

`src/ai.rs` holds the AI provider API. The `genai` adapter, stream operations, and input checks live in `src/ai/`.

`crates/app-core` opens a `WorkspaceEngine` for each workspace and calls these engine methods for every screen. `crates/mcp-server` calls the same methods for MCP tools.

## App data and credential profiles

Each app data folder has a stable profile in `profile.json`: `{ "version": 1, "id": "<26 characters>", "folder": "<absolute path>", "migrated": false, "local_device": null }`. The ID is 16 random bytes in lower-case base32 without padding. `local-core`'s `Profile::open` writes the file durably with a sibling file, flush and rename before any credential read or write. When `folder` differs from the folder Noura opened, the app data was copied or moved: Noura keeps the old file as `profile.previous.json`, writes a new ID and starts that profile signed out of sync with no AI keys. It claims none of the old profile's items.

`credentials::service(kind, profile)` is the only builder of credential service names: `org.noura.sync.v2.<id>` for sync device keys, journal keys, account heads, marks and the local device key, and `org.noura.ai.<id>` for provider keys, ChatGPT tokens and search keys. Item names stay the same. `DeviceKeychain`, `SystemCredentials` and the Windows local-persistence Credential Manager entry all take the profile, so macOS uses the same service in the data protection keychain and its login-keychain fallback, Windows uses it in Credential Manager target names, and Linux uses it as the Secret Service service attribute. `ProfileKeys` wraps both stores with the profile and finishes the one-time migration before serving a credential. The MCP server mode with `--app-data` opens the same profile as the desktop app on that folder.

On the first launch of a profile with `migrated: false`, `ProfileKeys::ensure_migrated` takes an exclusive lock on `noura-credential-migration.lock` in `directories::BaseDirs::data_local_dir()`, the same path for every profile of the user. It claims only the old items the profile's app data names: each `credentialRef` in `ai/providers.json`, `ai.json` and `ai/web.json`; the old sync device item for the server in `sync-account.json` and the journal-key, own-account-head, account-refusals and alerts-seen items of the device ID that item holds; and `noura.device.local` when `orb-grants.json` exists. Each item is written under its new service, read back and compared before the old item is deleted. An interruption leaves the old item, and the next launch repeats the move without duplicating anything. Any other old item stays untouched. A locked or failing store stops migration and the next credential access retries it; no new device key, local key or session is created while migration is pending.

When an old item is already gone, another profile claimed it first. The losing profile finishes migration without that key: its sync device is gone, so Settings > Sync shows "Sign in to sync again." over the sign-in button and the next sign-in enrolls a new device; a missing local key is made when it first signs a grant, which sends that key's earlier grants to review once; a missing AI key leaves its provider disconnected until you enter a key again. Migration records the local device ID in `profile.json` when it has one, and later writes of the local key update it.

Signing out deletes only the profile's own items. Deleting an app data folder leaves its credential items behind, and no profile can see another profile's items, so nothing offers to clean them up. [Threat model](../security/threat-model.md#secrets) covers the boundary. A downgrade to 0.4.x finds no items under the old service names, shows sync signed out and may make a new local key under the old name; upgrading again ignores that item because `migrated` is already true.

## Delete to the system trash

Deleting a note, task, or project moves its file to the operating system trash: the macOS Trash, the Windows Recycle Bin, or the freedesktop.org trash on Linux. People restore it there like any other file, so the app has no restore screen of its own. Expired chats follow the same path.

Some systems have no trash, and some volumes refuse the move. In that case the engine moves the file to `.noura/trash/<timestamp>/` in the workspace, so a delete never destroys data. On macOS the engine calls `NSFileManager`, because the Finder method asks for permission to control Finder.

The desktop app and the MCP server turn the system trash on with `WorkspaceEngine::set_system_trash`. Other embedders and the tests use `.noura/trash` unless they opt in.

## Duplicate a file

`WorkspaceEngine::copy_file` copies a file to a path that doesn't exist yet and refuses to overwrite. A copy of a note, task, or project gets a new ID and takes its title from the new file name, so both files keep their own identity. Other files, including Markdown without an ID, copy byte for byte. The copy reads the file on disk, so an edit the index hasn't seen yet still reaches the copy.

## Preserve durable writes

The engine writes files before it updates SQLite. An index failure after a file commit returns `repair-pending`. The next reconciliation rebuilds the derived projection. Startup reconciliation and the rebuild command work without prior SQLite state.

A rebuild indexes every file into `index.sqlite.next`, then copies that database into `index.sqlite` with SQLite's backup API in one transaction. Other processes that hold the index open, such as the MCP server, see the whole new index once the copy commits. Renaming the new file into place would leave their write-ahead log beside it, and SQLite would apply the old pages to the new file. Until the copy commits, `index.sqlite.next` marks the rebuild unfinished, and the next open runs it again.

Chat operations update two canonical Markdown files. The engine first stages both target byte sequences in `.noura/chat-mutations/`. Each staged record includes the expected base revisions. The engine then replaces and indexes both files before emitting the mutation event.

Startup and reconciliation replay pending intents when the files match recorded base or target revisions. A divergent external edit remains unchanged. The pending intent remains available for conflict resolution.

## Log and undo a run's changes

An AI run's tool calls change files through the same engine methods as everything else. Before a call runs, `app-core` opens a run scope on the call's thread with `WorkspaceEngine::open_run_scope`, naming the run and the call's idempotency key. While the scope is open, each create, edit or delete that thread makes, through object writes, raw Markdown saves, new files or object deletes, first copies the bytes it replaces to `.noura/undo/<run-id>/<revision>`, then adds a change line to the run's record, and only then touches the file. A change whose copy or line can't be written fails without changing the file, and a change whose own write fails takes its line back. Any other caller that writes for a run, such as a command's write-back, opens the same scope and gets the same log and undo.

`WorkspaceEngine::undo_run` reverses a run's changes, the newest first. It puts a file back only while the file holds the revision the run left: a new file goes to the trash, and an edited or deleted one gets its undo copy. A file that changed after the run keeps its bytes, and its line says `kept`. The record says `undo: undoing` until the last line settles, and each line's state reaches the disk before the next change, so calling `undo_run` again finishes an undo a quit cut short and changes nothing after one that finished. A record with a line that breaks the format refuses the undo with `run_log_malformed`.

`WorkspaceEngine::expire_undo_folders` removes a run's undo folder 30 days after its last copy, and the oldest folders first while they hold more than 500 MB, after it writes `undo: expired` to the run's record. `app-core` calls it once each launch, after it finishes the undos a quit cut short. Each run keeps its copies in a folder of its own, so a run that moves to another device can take its folder along.

Run records change in place many times during a run. `WorkspaceEngine::update_run_record` reads the record's file at the path the caller last saw, not the index, and finds a moved record by its ID. When the index refuses the record's new entry, the engine remembers that one path and indexes it on a later read, instead of marking the whole index stale. A walk that meets that record, as one a watcher's report of its folder starts, leaves it to that retry. A refusing index then holds up neither the run nor its chat.

## Files a run writes

A run's file tools, and later the write-back of commands that run on a staged copy of the workspace, change text files only through `WorkspaceEngine::write_text_checked` and `edit_text_checked`. Both first call `check_agent_write`, which refuses with `path_not_writable` and a `reason` in the error's details:

- an empty or absolute path, `..`, an empty part, a backslash or a control character
- a hidden folder or file, such as `.agents`, `.noura` or `.git`, and `node_modules` or `target` at the top
- the `Chats` folder, in any letter case
- `AGENTS.md` and `AGENTS.override.md` at any level, in any letter case
- a file that isn't Markdown or plain text
- a symlink on the way, a folder, or a file the Ignored files list hides
- a file, or new text, whose frontmatter declares `orb`, `orb-run`, `chat` or `chat-message`, read line by line so a malformed frontmatter still counts

`agent_path_refusal` holds the name rules alone, without the disk, and `fixtures/agent-files-v1.json` lists their cases.

Each write names the revision the caller last read, or none for a new file. Under the write lock, a file that no longer holds that revision, one that appeared, or one that went fails with `file_changed` and `currentRevision` in the details. The atomic write checks the revision again just before it replaces the file, so an edit from another app in between still wins. An edit applies `workspace_format::text_edit::apply_edits`, which matches each old text with CRLF read as LF and splices the bytes on disk, so nothing outside the replaced ranges moves. A replacement keeps the byte-order mark and the endings of unchanged lines, and a managed note's frontmatter when the new text has none. A write that would change a note's `id` or `type` fails with `identity_changed`, and a new file whose `id` another file holds, as the index or a walk finds it, with `duplicate_id`.

The change goes through the run's scope like any other: its undo copy and change line land before the bytes, which reach the disk before the call returns. A chat's `Plan.md` goes through `write_chat_plan` instead, which logs nothing, since the plan belongs to the chat.

## Write back a command's changes

Commands work in a staged copy of the workspace that `orb-runtime` keeps for each run (ADR 0011). `WorkspaceEngine::stage_sources` chooses the files to stage, as the file tree lists them, under the Orb's `reads` and `writes`, plus each staged project's `.git` and the folders of the skills that are on, which commands only read. After each command, `WorkspaceEngine::write_back` refuses, holds or applies each change: it shares the name rules above, minus the file type rule, holds removals and writes outside `writes` for the run's approvals, and writes the rest through the same logged, revision-checked atomic writes. A file you changed while the command ran keeps your version, and the command's becomes a conflict copy beside it. [Orb runtime architecture](orb-runtime.md#the-staged-workspace) describes each rule, the conflict copies and how a write-back a quit cut short finishes.

## Reconcile external changes

The watcher coalesces native paths and treats each event as a hint. A report of an application write whose bytes match the write journal reads as Noura's own. The engine walks only the reported paths: a file, or a folder with everything in it. It updates their index rows in one transaction and emits a typed event for the outside changes. Duplicate events and editor replacement files do not assign identity to a path.

`.noura/workspace.yaml` remains outside the object index. Keeping the manifest under Noura's hidden metadata directory leaves the workspace root entirely for user content. The watcher adopts the on-disk manifest behind the `manifest_update` write lock. The update journals its atomic write like other write sites. The watcher emits `workspace:manifest-updated`, so runtimes reread the file while the app is open.

An invalid partial manifest edit keeps the last valid snapshot. A later filesystem event retries the read.

A walk that can't open a folder or read a file keeps going. The engine keeps the index rows under that path, adds a plain `unreadable_folder` or `unreadable_file` diagnostic to the workspace state, and writes the operating system's reason to the log. An iCloud placeholder or a dataless file keeps its row and lists as not downloaded, because reading it would block on a download. When the watcher can't start, for example when Linux runs out of inotify watches, the workspace runs on the periodic rescan alone.

## Reconcile only what changed

The watcher thread marks the index dirty when a visible path changes, skipping paths this engine just wrote. A poll that takes the watcher's reports clears the mark. Reads such as the file list and chat list walk the workspace only while the mark is set, an index update failed, or the watcher is down. A create, move, copy, import or delete walks only the paths it changed. Autosaves and chat steps check just their own file: they re-read it and re-index it when its revision differs from the index. They walk everything only when the file moved or lost its ID.

Listing objects also re-reads the files whose object left the index when the index last found them malformed: frontmatter that doesn't parse, or nothing but a start of the opening `---` line, as in an empty file. Another app that rewrites a file in place empties it before it writes the new bytes, and the watcher can catch it then. Without the re-read, the object would drop out of the list until the watcher reported the rest of the write, while its file on disk was already whole again. A remembered file that's gone sends the listing on one walk, so an object another app moved lists at its new path. The engine forgets a file once a read finds it well formed or gone, or a rebuild finds it well formed. Two files with one stable ID both stay out of the list, as they do in the index.

One walk updates the index and builds the file list. Reconciliation compares only the stable IDs whose files changed, so a small edit costs the same in a large workspace. Up to 32 object changes go out as `object:created`, `object:updated`, `object:moved`, and `object:deleted` events. A larger batch, such as a git checkout or a sync pull, goes out as one `objects:changed` event. Its `changes` list carries the same payloads plus an `event` field. When the watcher queue overflows, the next poll walks the whole workspace and reports the changed paths in `file:changed` with `rescanned: true`.

The index runs SQLite in WAL mode with `synchronous=NORMAL`: the files stay canonical, and a rebuild restores anything the last transactions lost. A busy timeout lets the MCP server share the index file.

## Refresh desktop projections

Desktop projections share one refresh lifecycle. Object mutations, external changes, index updates, workspace readiness, and manifest changes schedule a coalesced typed-client read.

The lifecycle serializes reads and filters events by workspace ID. It rereads when the window regains focus or visibility. A failed background read leaves the last successful projection on screen. Editors own revision and conflict state, so projection refreshes cannot replace active drafts.

The desktop's watch thread updates the file list from the paths each change event names: `file:changed`, the object events and `search:index-updated` list them. `WorkspaceEngine::list_workspace_entries_at` walks those paths and the folders above them, and the thread puts what it finds in place of what the list showed there. It lists the whole workspace again after a rescan, a `workspace:manifest-updated` event, an event it missed, or more than 256 changed paths. It does the same when another app removed a path, since the file may have moved to a path no report names yet.

## Query calendar intervals

Calendar projects the `due`, `date`, and `start` properties without changing their source files. Queries use half-open ranges. A valid `end` after `start` creates an interval. The query returns that entry when its interval overlaps the requested range.

Missing, malformed, mixed-format, and non-increasing ends create point entries. Timed values compare as instants. Date-only values compare as civil dates. A date-only point occupies one day.

Calendar results sort by start, title, source ID, and property.

## Keep plugin state disposable

Plugins and interface code can't reach `IndexStore`. Plugins work through the `noura:plugin` interfaces, such as `workspace` and `objects`, with the capabilities you approved. The engine validates each value against the object type's schema before it serializes frontmatter.

The [plugin runtime](plugin-runtime.md) starts the plugins `.noura/workspace.yaml` enables and checks each call against the capabilities you approved. Plugin data stays in workspace files.
