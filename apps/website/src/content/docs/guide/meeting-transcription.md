---
title: Meeting Transcription
navLabel: Meeting Transcription
description: Record microphone and system audio locally, save meeting transcripts and summaries as Markdown files, and trigger post-meeting Orbs.
tab: guide
group: Voice
order: 8
contentType: How-to
---

The **Transcription** plugin captures your microphone and system audio locally through Noura’s native speech engine (`crates/speech`) and writes meeting notes and transcripts directly as Markdown files in your workspace. No external bot joins your call, raw audio never passes through Noura servers, and recording works offline once you download a speech model.

## Enable Transcription and select a model

New workspaces turn on **Transcription** by default. Open **Settings > Plugins > Transcription** to make sure it’s on and pick a model from the shared 64-model catalog (`mit`, `apache-2.0`, `cc-by-4.0`, and `cc-by-sa-4.0`, plus `silero-vad-v6.2` for voice activity detection on non-streaming models).

1. Under **Models**, choose your language in the top right dropdown to view accuracy grades (A through F) for that language.
2. Filter with **Search models**, **Live preview**, or **Translates** if you need streaming text or translation.
3. Click the download button beside a model, then select it once it appears under **On this computer**.

Models downloaded here are shared with **Dictation**, so you download each file once. For CPU speed comparisons and highlights across recommended models such as **Parakeet Ultra** (740 MB, 25 languages), **Parakeet Unified English 0.6B**, **Whisper Small**, and **Whisper Large v3 Turbo**, see the table in [Dictation](/docs/guide/dictation/). To remove an unused model later, click its trash icon and confirm **Delete**.

## Record a meeting

When another application turns on your microphone, Noura can show a notification offering to start recording, though it never starts recording automatically.

1. Start a session from the menu bar (**Start Transcription**), the command palette (**New Transcription**), or the global shortcut <kbd>Ctrl+Alt+T</kbd>. In a meeting note you already have, click **Start** at the top. If you see **Download speech model** there instead, click it and download a model first.
2. Speak normally during your call or lecture. Noura captures both your microphone and system audio locally.
3. Click **Stop** at the top of the note, choose **Stop Transcription** in the menu bar, or press <kbd>Ctrl+Alt+T</kbd> again.

When the session stops, Noura writes the meeting note and transcript Markdown files into `Meetings/<title>/` by default, or inside the linked project’s folder when you choose the project folder rule.

## Configure workspace transcription settings

Workspace-specific options live under **Settings > Plugins > Transcription** and save to `.noura/settings/transcription.yaml`, which syncs with the workspace across devices.

| Setting | Options and behavior |
| --- | --- |
| **Folder rule** | Save meetings inside the linked project’s folder or always under `Meetings/`. |
| **Audio retention** | Drop the recording after transcription (default), keep a WAV file in the meeting folder (syncs with the workspace), or keep it in local app data for a set number of days (default 30 days). |
| **Summary provider** | Choose which configured AI provider generates the meeting summary and extracts action items. |
| **Summary language** | Override the language used for generated summaries. |
| **Summary prompt** | Supply custom instructions to guide summary structure and detail. |

To generate automatic summaries, enable the **AI** plugin and connect a provider under **Settings > Plugins > AI**. Speech models themselves stay in your local app data folder and never sync inside workspaces.

## Trigger post-meeting Orbs

When transcription finishes, the plugin emits the `transcription.finished` event. Any Orb declaring `event transcription.finished` in its `triggers` list can run automatically right after a call to turn commitments into tasks or draft a follow-up brief.

```yaml
triggers:
  - event transcription.finished
```

See [Orbs](/docs/guide/orbs/) to review signed grants, budgets, and approval rules for event-driven runs.

## Operating system permissions and Linux Wayland notes

Recording microphone and system audio requires OS access:

- **macOS**: Grant **Microphone** access when prompted on first capture.
- **Linux X11 and Wayland**: Under Wayland, Noura registers global shortcuts through the desktop’s GlobalShortcuts portal. On desktops without that portal, bind `noura --shortcut transcription/transcription` inside your desktop shortcut settings.
- **Linux system audio**: System audio recording reads from your sound server’s default monitor source.

## Next steps

Adjust voice dictation, automate follow-ups, or diagnose audio capture problems.

- Dictate short text directly into any app with [Dictation](/docs/guide/dictation/).
- Connect a summary provider in [AI Chat and Providers](/docs/guide/ai-chat/).
- Run Orbs automatically from `transcription.finished` in [Orbs](/docs/guide/orbs/).
- Fix audio, shortcut, or monitor-source issues in [Troubleshooting](/docs/reference/troubleshooting/).
