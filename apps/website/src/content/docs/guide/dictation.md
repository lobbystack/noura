---
title: Dictation
navLabel: Dictation
description: Download commercially licensed local speech models, configure global dictation shortcuts, add custom words, and paste text into any desktop app offline.
tab: guide
group: Voice
order: 7
contentType: How-to
---

The **Dictation** plugin transcribes speech from your microphone through Noura’s native speech engine (`crates/speech`) and inserts text into whichever app has focus. Raw audio never leaves your computer, and dictation runs fully offline once you download a model. Speech models and dictation preferences stay in your device’s app data folder (`plugin-settings/dictation.yaml`), so they apply across every workspace and never sync.

## Download a local speech model

Noura bundles a catalog of 64 commercially licensed speech recognition models (`mit`, `apache-2.0`, `cc-by-4.0`, and `cc-by-sa-4.0`), plus `silero-vad-v6.2` for voice activity detection on non-streaming models. Models downloaded for Dictation are shared with **Meeting Transcription**.

1. Open **Settings > Plugins** and select **Dictation**. It starts off in new workspaces, so turn it on.
2. Under **Models**, pick your language from the dropdown in the top right to display accuracy grades (A through F) for that language.
3. Use **Search models**, **Live preview**, or **Translates** to filter the catalog.
4. Click the download button beside a model, then select it once it moves under **On this computer**.

| Model | License | Size | Wait (30s audio on CPU) | Highlights |
| --- | --- | --- | --- | --- |
| **Parakeet Ultra** | `cc-by-4.0` | 740 MB | 2.3s | Recommended default; 25 languages, Grade A in English |
| **Parakeet Unified English 0.6B** | `cc-by-4.0` | 731 MB | 2.1s | English only; supports **Live preview** streaming |
| **Parakeet TDT-CTC 110M** | `cc-by-4.0` | 135 MB | 0.6s | English only; small and fast on laptops |
| **Moonshine Streaming Tiny** | `mit` | 50 MB | 0.5s | English only; **Live preview** streaming |
| **Canary 180M Flash** | `cc-by-4.0` | 218 MB | 1.4s | 4 languages; supports translation |
| **Canary 1B v2** | `cc-by-4.0` | 1.1 GB | 3.6s | 25 languages; supports translation |
| **Whisper Small** | `apache-2.0` | 270 MB | 5.1s | 99 languages; supports translation |
| **Whisper Medium** | `apache-2.0` | 832 MB | 15.6s | 99 languages; supports translation |
| **Whisper Large v3 Turbo** | `apache-2.0` | 886 MB | 21.0s | 100 languages; broad multilingual coverage |
| **Qwen3-ASR 0.6B** | `apache-2.0` | 850 MB | 5.7s | 30 languages |

Each model row displays language grades, a four-bar CPU speed meter, and disk size. To free space later, click the trash icon beside a downloaded model and confirm **Delete**.

## Configure the global shortcut and activation mode

Press the global dictation shortcut from any app to start speaking:

- **macOS**: <kbd>Alt+Space</kbd> (Option+Space)
- **Windows and Linux**: <kbd>Ctrl+Space</kbd>

To change the shortcut, open **Settings > Plugins > Dictation > Shortcuts**, click the current key binding, and press your new combination. Press <kbd>Esc</kbd> to keep the old shortcut, or click **Reset** to restore the plugin default.

Choose how the shortcut controls recording:

- **Hold or tap** (default): Hold for 300 ms or longer and release to stop, or tap briefly to keep recording until the next press.
- **Hold**: Record only while the shortcut is held down.
- **Toggle**: Press once to start and press again to stop.

## Choose the indicator and sounds

While you dictate, a small indicator shows above every app, full-screen ones too. Its ribbon moves with your voice, then turns into a ring while Noura writes your text. Soft sounds mark the start, the stop, and a recording where Noura heard nothing.

Change both in **Settings > Plugins > Dictation**:

- **Indicator**: Show it at the **Top** (default) or **Bottom** of the screen you’re working on, or turn it **Off**.
- **Sounds**: On by default.

On a few Wayland desktops, apps can’t show a window above others. Dictation then plays its sounds only, and its settings page says so.

## Add custom words and pick a paste method

Add domain terms, acronyms, or proper names to your custom words list in **Settings > Plugins > Dictation** to improve spelling accuracy in recognized text.

Choose between two paste methods:

- **Clipboard** (default): Inserts text through the clipboard and restores its prior contents afterward. On Linux, Noura restores the clipboard after a 500 ms timer.
- **Typing**: Simulates keystrokes directly for apps that block paste commands.

The menu bar icon exposes **Copy Last Dictation** plus model and language submenus so you can re-copy recent text or switch models without opening Settings.

## Operating system permissions and Linux Wayland notes

Native audio capture, global shortcuts, and pasting into other apps depend on operating system permissions.

- **macOS**: Grant **Microphone** access for recording and **Accessibility** access so Noura can paste or type text into other apps. Noura prompts the first time each permission is needed.
- **Linux X11 and Wayland**: Under Wayland, apps can’t monitor global keys directly. Noura registers shortcuts through the desktop’s GlobalShortcuts portal (which asks you once to confirm). On desktops without that portal, bind `noura --toggle-dictation` inside your desktop shortcut settings. Each invocation sends a press followed by a release.
- **Linux Wayland pasting**: Install `wtype`, `dotool`, or `ydotool` so Noura can deliver paste keystrokes into other apps under Wayland.

## Next steps

Record full calls with system audio, review shortcuts, or resolve permission problems.

- Capture microphone and system audio meetings in [Meeting Transcription](/docs/guide/meeting-transcription/).
- Browse default app shortcuts in [Keyboard Shortcuts](/docs/guide/keyboard-shortcuts/).
- Check microphone, shortcut, and paste fixes in [Troubleshooting](/docs/reference/troubleshooting/).
