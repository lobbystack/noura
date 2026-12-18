---
title: Dictation and Meeting Transcription
navLabel: Dictation & transcription
description: Download commercially licensed local speech-to-text models, dictate into any desktop app, and transcribe meetings offline.
tab: guide
group: Intelligence & Voice
order: 6
contentType: How-to
---

Dictation and Meeting Transcription capture audio locally through Noura’s native speech engine (`crates/speech`) and run open-weight speech-to-text models directly on your computer. Raw audio never passes through Noura servers, and both workflows run offline once you download a model. Speech models and device settings stay in your app data folder rather than syncing inside your workspaces.

## Download a local speech model

Noura bundles a catalog of 64 commercially licensed speech recognition models (`mit`, `apache-2.0`, `cc-by-4.0`, and `cc-by-sa-4.0`), plus `silero-vad-v6.2` for voice activity detection on non-streaming models.

1. Open **Settings > Plugins** and select **Dictation** or **Transcription** (turn the plugin on if it’s off).
2. Under **Models**, pick your language from the dropdown in the top right to display accuracy grades (A through F) for that language.
3. Use **Search models**, **Live preview**, or **Translates** to filter the catalog.
4. Click the download button beside a model, then select it once it moves under **On this computer**.

| Model | License | Size | Wait (30s audio on CPU) | Highlights |
| --- | --- | --- | --- | --- |
| **Parakeet Ultra** | `cc-by-4.0` | 740 MB | 2.3s | Recommended default; 25 languages, Grade A in English |
| **Parakeet Unified English 0.6B** | `cc-by-4.0` | 731 MB | 2.1s | English only; supports **Live preview** streaming |
| **Parakeet TDT-CTC 110M** | `cc-by-4.0` | 135 MB | 0.6s | English only; lightweight and fast on laptops |
| **Moonshine Streaming Tiny** | `mit` | 50 MB | 0.5s | English only; **Live preview** streaming |
| **Canary 180M Flash** | `cc-by-4.0` | 218 MB | 1.4s | 4 languages; supports translation |
| **Canary 1B v2** | `cc-by-4.0` | 1.1 GB | 3.6s | 25 languages; supports translation |
| **Whisper Small** | `apache-2.0` | 270 MB | 5.1s | 99 languages; supports translation |
| **Whisper Medium** | `apache-2.0` | 832 MB | 15.6s | 99 languages; supports translation |
| **Whisper Large v3 Turbo** | `apache-2.0` | 886 MB | 21.0s | 100 languages; broad multilingual coverage |
| **Qwen3-ASR 0.6B** | `apache-2.0` | 850 MB | 5.7s | 30 languages |

Each model row displays language grades, a four-bar CPU speed meter, and disk size. To free space later, click the trash icon beside a downloaded model and confirm **Delete**.

## Dictate into Noura or any desktop app

The **Dictation** plugin transcribes speech from your microphone and inserts it into whichever app has focus. All dictation preferences live on this device under `plugin-settings/dictation.yaml`, so they stay consistent across every workspace.

### Default shortcuts and activation modes

Press the global dictation shortcut from any app:

- **macOS**: <kbd>Alt+Space</kbd> (Option+Space)
- **Windows and Linux**: <kbd>Ctrl+Space</kbd>

To change the shortcut, open **Settings > Plugins > Dictation > Shortcuts**, click the current key binding, and press your new combination. Press <kbd>Esc</kbd> to keep the old shortcut, or click **Reset** to restore the plugin default.

Choose how the shortcut controls recording:

- **Hold or tap** (default): Hold for 300 ms or longer and release to stop, or tap briefly to keep recording until the next press.
- **Hold**: Record only while the shortcut is held down.
- **Toggle**: Press once to start and press again to stop.

### Custom words, pasting, and menu bar items

Add domain terms, acronyms, or proper names to your custom words list in **Settings > Plugins > Dictation** to improve spelling accuracy.

Choose between two paste methods:

- **Clipboard** (default): Inserts text through the clipboard and restores its prior contents afterward. On Linux, Noura restores the clipboard after a 500 ms timer.
- **Typing**: Simulates keystrokes directly for apps that block paste commands.

The menu bar icon exposes **Copy Last Dictation** plus model and language submenus.

## Transcribe meetings and lectures

The **Transcription** plugin records your microphone and system audio locally, with no external bot joining your call. When another app turns on the microphone, Noura can notify you and offer to start recording, though it never records automatically.

1. Enable **Transcription** in **Settings > Plugins** and confirm a speech model is downloaded.
2. Start or stop a recording from the menu bar (**Start Transcription** / **Stop Transcription**), the command palette (**New Transcription**), or the global shortcut <kbd>Ctrl+Alt+T</kbd>.
3. Stop the session when the meeting ends. Noura writes the meeting note and transcript Markdown files into `Meetings/<title>/` (or into the chosen project’s folder if you use the project folder rule).

Under **Settings > Plugins > Transcription**, configure these workspace settings (stored in `.noura/settings/transcription.yaml`):

- **Folder rule**: Save meetings inside the linked project’s folder or always under `Meetings/`.
- **Audio retention**: Drop the recording after transcription (default), keep a WAV file in the meeting folder (syncs with the workspace), or keep it in local app data for a set number of days (default 30 days).
- **Summary provider, language, and prompt**: Choose which configured AI provider writes the summary and extracts action items, override the summary language, or supply custom summary instructions.

When transcription completes, the plugin emits `transcription.finished`. An Orb configured with `event transcription.finished` in its triggers can automatically turn commitments into tasks or draft a follow-up brief.

## Operating system permissions and Linux Wayland notes

Native audio capture, global shortcuts, and pasting into other apps depend on operating system permissions.

- **macOS**: Grant **Microphone** access for recording and **Accessibility** access so Noura can paste or type text into other apps. Noura prompts the first time each permission is needed.
- **Linux X11 and Wayland**: Under Wayland, apps can’t monitor global keys directly. Noura registers shortcuts through the desktop’s GlobalShortcuts portal (which asks you once to confirm). On desktops without that portal, bind `noura --toggle-dictation` or `noura --shortcut transcription/transcription` inside your desktop shortcut settings. Each invocation sends a press followed by a release.
- **Linux Wayland pasting**: Install `wtype`, `dotool`, or `ydotool` so Noura can deliver paste keystrokes into other apps under Wayland.
- **Linux system audio**: System audio recording reads from your sound server’s default monitor source.

## Next steps

Configure shortcuts, trigger post-meeting routines, or troubleshoot audio permissions below.

- Learn how to rebind other keys in [Keyboard Shortcuts](/docs/getting-started/keyboard-shortcuts/).
- Wire `transcription.finished` to an automated routine in [AI Chat and Orbs](/docs/guide/ai-and-orbs/).
- Check microphone, shortcut, and paste fixes in [Troubleshooting](/docs/guide/troubleshooting/).
