---
title: Install Noura and create your first workspace
navLabel: Install and Start
description: Download Noura for macOS, Windows, or Linux, open a folder as a workspace, and write your first note.
tab: getting-started
group: Start Here
order: 3
contentType: Tutorial
---

You can install Noura from a prebuilt desktop package, pick any folder as your workspace, and start writing in Markdown right away. No account or internet connection is required for local use.

> [!NOTE] Noura is an early alpha release. Keep regular backups of important workspace folders.

## Download and install

Grab the latest release package for your operating system. Each link always serves the newest published version, and you can browse earlier builds on the [releases page](https://github.com/lobbystack/noura/releases).

| Platform | Details | Installer |
| --- | --- | --- |
| macOS | Apple silicon and Intel | [Noura-macOS.dmg](https://github.com/lobbystack/noura/releases/latest/download/Noura-macOS.dmg) |
| Windows | Windows 10 and 11 | [Noura-Windows.msi](https://github.com/lobbystack/noura/releases/latest/download/Noura-Windows.msi) |
| Linux | `x86_64` AppImage | [Noura-Linux.AppImage](https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.AppImage) |
| Linux | Debian/Ubuntu `.deb` | [Noura-Linux.deb](https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.deb) |

Run the installer for your platform:

1. On macOS, open `Noura-macOS.dmg` and drag Noura into **Applications**. If you test an unsigned or ad hoc build and macOS blocks the first launch, open **System Settings** > **Privacy & Security** and choose **Open Anyway**.
2. On Windows, run `Noura-Windows.msi`. If Windows SmartScreen warns you, choose **More info**, then **Run anyway**.
3. On Linux, either install `Noura-Linux.deb` or make `Noura-Linux.AppImage` executable and launch it.

## Open or create a workspace

The first time Noura launches, it asks you to pick a folder on your computer. Your files stay right where they are, and Noura adds a `.noura/` folder to store workspace metadata.

1. Choose **Open folder…** to turn an existing folder of Markdown files into a workspace, or reopen a folder that already contains `.noura/workspace.yaml`.
2. Choose **New workspace…** to pick a folder for a brand-new workspace. Noura names the workspace after the folder itself, so renaming the folder renames the workspace.
3. Later, select the workspace name in the top-left title bar to switch between recent workspaces (up to 20), pick **Open folder…**, pick **New workspace…**, or choose **Remove from recents** from a recent item’s options menu. Removing a workspace from recents leaves its folder untouched on disk.

When Noura opens a workspace with no tabs open, you land on the **Inbox**. It greets you for the time of day. It lists items waiting for you, workspace problems under **Needs attention**, plugin sections, and your five newest notes.

## Check your enabled plugins

Every new workspace turns on `calendar`, `dictation`, `projects`, `tasks`, and `transcription` out of the box. The `ai` plugin starts turned off so Noura never sends workspace content to an AI provider before you choose one.

Open **Settings** (<kbd>⌘,</kbd> on macOS, <kbd>Ctrl+,</kbd> on Windows and Linux) and select **Plugins** to turn built-in workflows on or off for the current folder. Turning a plugin off hides its views while leaving its Markdown files intact. See [Plugins Overview](/docs/plugins/overview/) for details.

## Write your first note

Create a Markdown note to verify that saving and search work on your folder.

1. Press <kbd>⌘N</kbd> on macOS or <kbd>Ctrl+N</kbd> on Windows and Linux. You can also right-click in the file tree and choose **New note**.
2. Type a name in the title field above the editor, or start directly with a `#` heading that matches the file name.
3. Write a few lines of Markdown, including a checklist item (`- [ ] Try search`) or a link (`[[Second note]]`).
4. Pause typing for a moment. Noura saves automatically after `300 ms` of inactivity, or every 2 seconds during continuous typing. Press <kbd>⌘S</kbd> or <kbd>Ctrl+S</kbd> to save immediately.
5. Open the search dialog with <kbd>⌘K</kbd> or <kbd>Ctrl+K</kbd> and type a word from your note to jump back to it.

## Build from source (optional)

If you prefer running Noura from a Git checkout, install `rustup` first. On Intel or AMD computers, also install NASM 2.14 or newer on your `PATH` so the AVIF image decoder can compile. On Windows, install Git Bash to run repository scripts.

```sh
git clone https://github.com/lobbystack/noura.git
cd noura
rustup toolchain install
rustup target add wasm32-wasip2
scripts/build-shipped-plugins.sh
cargo run -p desktop
```

`scripts/build-shipped-plugins.sh` builds the shipped WebAssembly plugins into `apps/desktop/packaging/plugins`, and `cargo run -p desktop` loads them from there.

## Next steps

Continue with these guides to get more out of your workspace:

- [How workspaces work](/docs/getting-started/how-workspaces-work/): understand `.noura/`, local indexes, and conflict handling.
- [Notes and Markdown](/docs/guide/notes-and-markdown/): explore links, embeds, callouts, tables, and editor preferences.
- [Keyboard shortcuts](/docs/getting-started/keyboard-shortcuts/): keep the default keymap close at hand.
