---
title: Install Noura and create your first workspace
navLabel: Install and Start
description: Download Noura for macOS, Windows, or Linux, open a folder as a workspace, and write your first note.
tab: getting-started
group: Start Here
order: 3
contentType: Tutorial
---

Install Noura, pick any folder on your computer, and start writing in Markdown right away. You don’t need an account or an internet connection to work locally.

> [!NOTE] Noura is an early alpha release. Keep regular backups of important workspace folders.

## Download and install

Download the installer for your operating system. Each link points to the newest release, and earlier builds live on the [releases page](https://github.com/lobbystack/noura/releases).

| Platform | Details | Installer |
| --- | --- | --- |
| macOS | Apple silicon and Intel | [Noura-macOS.dmg](https://github.com/lobbystack/noura/releases/latest/download/Noura-macOS.dmg) |
| Windows | Windows 10 and 11 | [Noura-Windows.msi](https://github.com/lobbystack/noura/releases/latest/download/Noura-Windows.msi) |
| Linux | `x86_64` AppImage | [Noura-Linux.AppImage](https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.AppImage) |
| Linux | Debian/Ubuntu `.deb` | [Noura-Linux.deb](https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.deb) |
| Linux | Fedora/openSUSE `.rpm` | [Noura-Linux.rpm](https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.rpm) |

Run the installer for your platform:

1. On macOS, open `Noura-macOS.dmg` and drag Noura into **Applications**. If you’re testing an unsigned or ad hoc build and macOS blocks the first launch, open **System Settings** > **Privacy & Security** and select **Open Anyway**.
2. On Windows, run `Noura-Windows.msi`. If Windows SmartScreen shows a warning, select **More info**, then **Run anyway**.
3. On Linux, install `Noura-Linux.deb` or `Noura-Linux.rpm`, or make `Noura-Linux.AppImage` executable and run it.

### Install on Fedora

```sh
sudo dnf install https://github.com/lobbystack/noura/releases/latest/download/Noura-Linux.rpm
```

### Install on openSUSE

zypper checks the package against Noura’s key, so add the key first:

```sh
sudo rpm --import https://noura.app/linux/rpm/repodata/repomd.xml.key
sudo zypper install ./Noura-Linux.rpm
```

The key’s fingerprint is `{{linux-key-fingerprint}}`. To check it before you add the key, run `curl -fsSL https://noura.app/linux/rpm/repodata/repomd.xml.key | gpg --show-keys`.

### Install on Arch Linux

Add Noura’s signed repository once, and install Noura from it:

```sh
curl -fsSL https://noura.app/linux/arch/noura.asc | sudo pacman-key --add -
sudo pacman-key --lsign-key {{linux-key-fingerprint}}
printf '\n[noura]\nSigLevel = Required\nServer = https://noura.app/linux/arch\n' | sudo tee -a /etc/pacman.conf
sudo pacman -Syu noura
```

`sudo pacman -Syu` then updates Noura with the rest of your system.

## Open or create a workspace

The first time Noura launches, it asks you to pick a folder on your computer. Your files stay where they are, and Noura adds a `.noura/` folder for workspace metadata.

1. Choose **Open folder…** to turn an existing folder of Markdown files into a workspace, or reopen a folder that already has `.noura/workspace.yaml`.
2. Choose **New workspace…** to pick a folder for a new workspace. Noura names it after the folder, so renaming the folder renames the workspace.
3. Later, select the workspace name in the top-left title bar to switch between recent workspaces (up to 20), open or create another one, or choose **Remove from recents** from an item’s menu. Removing a workspace from recents leaves its folder untouched on disk.

When Noura opens a workspace with no tabs open, the Files home page shows **Recent**, plus **Waiting for you** and **Needs attention** whenever items need action.

## Check your enabled plugins

New workspaces turn on `calendar`, `dictation`, `projects`, `tasks`, and `transcription` by default. The `ai` plugin starts off so nothing goes to an AI provider until you pick one.

Open **Settings** (<kbd>⌘,</kbd> on macOS, <kbd>Ctrl+,</kbd> on Windows and Linux) and go to **Plugins** to turn plugins on or off for the current folder. Turning a plugin off hides its views and leaves its Markdown files on disk. See [Plugins Overview](/docs/plugins/overview/) for details.

## Write your first note

Create a note to check that saving and search work on your folder.

1. Press <kbd>⌘N</kbd> on macOS or <kbd>Ctrl+N</kbd> on Windows and Linux. You can also right-click in the file tree and choose **New note**.
2. Enter a name in the title field above the editor, or start with a `#` heading that matches the file name.
3. Write a few lines of Markdown, such as a checklist item (`- [ ] Try search`) or a link (`[[Second note]]`).
4. Pause for a moment. Noura saves after `300 ms` of idle time, or every 2 seconds while you type. Press <kbd>⌘S</kbd> or <kbd>Ctrl+S</kbd> to save right away.
5. Open search with <kbd>⌘K</kbd> or <kbd>Ctrl+K</kbd> and type a word from your note to jump back to it.

## Build from source (optional)

To run Noura from a Git checkout, install `rustup` first. On Intel or AMD computers, also install NASM 2.14 or newer on your `PATH` so the AVIF image decoder can compile. On Windows, install Git Bash to run repository scripts.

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

- [How workspaces work](/docs/getting-started/how-workspaces-work/): what lives in `.noura/`, where local indexes go, and how conflicts are handled.
- [Notes and Markdown](/docs/guide/notes-and-markdown/): links, embeds, callouts, tables, and editor preferences.
- [Keyboard shortcuts](/docs/guide/keyboard-shortcuts/): default key bindings on macOS, Windows, and Linux.
