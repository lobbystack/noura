---
title: Troubleshooting
navLabel: Troubleshooting
description: Resolve sync conflicts, rebuild search indexes, collect redacted diagnostic logs, run package smoke checks, and fix plugin or speech issues.
tab: reference
group: Reference & Help
order: 3
contentType: Troubleshooting
---

If Noura runs into trouble, your workspace files stay on disk. Here’s how to resolve sync conflicts, rebuild a stale search index, collect redacted diagnostic logs, run `--smoke`, and fix common plugin, AI, or speech issues.

## Resolve sync conflicts and recovery prompts

Noura never overwrites diverging edits silently. Open **Settings > Sync**. What waits for your decision is at the top, and Noura asks one question at a time about each file:

- **Conflicts**: when two devices edit the same non-text file or frontmatter field, Noura shows a row for each version, with the text only that version has and a **Keep** button. If one side deleted the file, its row has a **Delete** button instead.
- **Versions to check**: if a local file differs from the synced copy when connecting a folder, pick **Keep synced**, **Keep local**, or **Keep both**.
- **Notes waiting for you**: when a collaborator’s edit prevents a text note from merging, or a rename moves it outside a restricted folder, click **Keep good version**.
- **Deleted on another device while this one was away**: choose **Delete** to accept the removal or **Keep** to restore the file.
- **Workspace full / Plan limit**: delete files or free space when **Workspace full** appears, or click **Manage billing** in **Settings > Account** after a failed payment.
- **Sync stopped / Chain mismatch**: if a server was restored from an older backup, use **Reset devices** in **Settings > Account** or **Set up sync again** in **Settings > Sync**. Confirming **Set up sync again** closes the workspace on the server for all members while leaving files on every computer; you then invite members again.

> [!IMPORTANT] If you lose your recovery kit and see **This kit can’t recover your account**, a server restore predates your kit’s devices. Run **Reset devices** and verify with an owner or admin in any shared workspace.

## Rebuild a stale or missing search index

Because `index.sqlite` is a derived cache, you can safely delete it whenever search results look stale or out of sync with disk.

1. Quit Noura (and stop any external MCP server pointing at the workspace).
2. Locate the workspace’s `index.sqlite` (and any `index.sqlite-wal` or `index.sqlite-shm` files beside it) inside your device’s local app data folder:
   - **macOS**: `~/Library/Application Support/org.noura.Noura/`
   - **Windows**: `%LOCALAPPDATA%\noura\Noura\data\`
   - **Linux**: `~/.local/share/noura/`
3. Delete `index.sqlite` and its `-wal` / `-shm` companion files.
4. Reopen Noura and open the workspace.

Noura rebuilds the entire index from your Markdown files into `index.sqlite.next` and swaps it in atomically once complete. Your notes, tasks, and settings never change during a rebuild.

If a file sits in a cloud-synced folder that evicts files to online-only placeholders, Noura keeps its existing index row and marks it as not downloaded instead of stalling on a network read. Download those files locally so Noura can read and index them.

## Collect redacted diagnostic logs

Noura writes structured local logs to `logs/noura.log` inside your app data folder, rotating at 1 MB and keeping up to 3 rotated files (`noura.log.1` through `noura.log.3`).

To share a bug report without leaking note titles or paths:

1. Open **Settings > About Noura**.
2. Click **Copy diagnostics**.
3. Paste the report into your support message or issue.

The copied report includes your Noura version, OS and architecture, indexed file count, problem counts by kind, and the last 200 log lines. Before copying, Noura redacts known workspace and recent names, file paths, file names with extensions, named fields (such as `path=`, `name=`, `title=`, and `query=`), and quoted text.

> [!TIP] To raise verbosity temporarily when investigating a startup issue from a terminal, pass `RUST_LOG=debug` when launching Noura. Don’t share unredacted `noura.log` files publicly, as they may contain local paths.

## Run package smoke checks

Packaged builds include a `--smoke` flag that verifies every shipped plugin starts inside Wasmtime, confirms the collaboration sandbox runs, and opens a window until the first frame renders. Run it from a terminal if a fresh install fails to start, or if Tasks or Calendar is missing:

```bash
# macOS
/Applications/Noura.app/Contents/MacOS/Noura --smoke

# Linux
noura --smoke

# Windows (PowerShell)
& "C:\Program Files\Noura\Noura.exe" --smoke
```

The command prints which shipped plugins initialized and whether the collaboration sandbox passed, then exits with status `0` (or prints an error and exits within 120s if no window draws).

## Fix plugin and watcher issues

When a plugin fails or external edits stop appearing right away, check these causes:

- **Plugin stopped after failures**: if a plugin traps, exceeds 256 MiB of memory, or times out three times within a minute, Noura stops it until you open its page under **Settings > Plugins** and click **Try again**, or restart Noura.
- **Not installed on this computer**: the workspace’s `.noura/workspace.yaml` lists a plugin that this device hasn’t installed yet. Install the plugin on this machine or toggle it off for the workspace.
- **Capability refused (`capability-not-declared`)**: open the plugin’s page in **Settings > Plugins** and click **Modify** beside **Permissions**. Then turn the permission back on.
- **Linux file watcher stopped**: if Linux hits its `inotify` watch limit, Noura falls back to periodic rescans. Raise `fs.inotify.max_user_watches` in your system configuration for immediate reloads.
- **Unreadable folder or file**: check OS file permissions on the affected path. Noura keeps going and logs `unreadable_folder` or `unreadable_file` in diagnostics.

## Fix speech, shortcut, and paste problems

Voice and global shortcut problems usually come down to missing models, OS permissions, or Wayland compositor rules:

- **Dictation won’t start**: open **Settings > Plugins > Dictation** and verify at least one model appears selected under **On this computer**.
- **Shortcut refused or ignored**: in **Settings > Plugins > Dictation > Shortcuts**, look for **These keys didn’t register. Choose others.** and pick a key combination not claimed by your OS.
- **Shortcuts under Wayland**: confirm the desktop’s GlobalShortcuts portal prompt, or bind `noura --toggle-dictation` (or `noura --shortcut transcription/transcription`) in your desktop environment settings.
- **Text doesn’t paste into another app**: on macOS, enable **Accessibility** permission for Noura in System Settings. On Linux Wayland, install `wtype`, `dotool`, or `ydotool`. For apps that reject clipboard pastes, switch the Dictation paste method to **Typing**.
- **No system audio on Linux**: verify your sound server exposes a default monitor source for loopback capture.

## Fix AI provider and MCP errors

Check credentials and local configuration when AI chat or external tools can’t connect:

- **Authentication or billing error**: provider errors appear as one plain sentence, with the error code in your local logs. Re-save your key in **Settings > Plugins > Chat**, or check your provider credit balance and ChatGPT Plus/Pro plan status.
- **Ollama unreachable**: confirm Ollama is running locally and accepts requests at `http://localhost:11434/v1/` (or update **Address** under **Local or custom**).
- **Orb paused**: editing an Orb’s allowed tools or triggers outside Noura’s controls pauses it until you approve the diff in the review dialog.
- **MCP connection failed**: open **Settings > External tools** and click **Test connection** to verify the `noura mcp` binary path and `--workspace` directory argument.

## Next steps

- Learn how workspaces separate canonical files from local indexes in [How Workspaces Work](/docs/getting-started/how-workspaces-work/).
- Review plugin permission controls in [Plugins Overview](/docs/plugins/overview/).
- Manage recovery kits and devices in [Encrypted Sync](/docs/guide/encrypted-sync/) and [Sharing and Permissions](/docs/guide/sharing-and-permissions/).
