---
title: Orbs
navLabel: Orbs
description: Define scheduled and event-driven AI routines as Markdown files, review signed grants, understand Rule of Two taint tracking, and manage budgets and sandboxes.
tab: guide
group: AI & Orbs
order: 10
contentType: How-to
---

An **Orb** is an AI routine defined as a Markdown file in your workspace. It declares the tools it may call, an approval mode, and optional schedule or event triggers. Orbs live under `Orbs/<title>/<title>.md` (`type: orb`) beside `Memory.md`, `Heartbeat.md`, and run logs under `Runs/YYYY-MM-DD/orb-run_<ulid>.md`.

Because every note, task, project, and plugin record in a Noura folder is plain Markdown, Orbs can manage your personal second brain or company workspace directly. Run scheduled, event-driven, or on-demand Orbs to create and assign tasks, write and update documentation, organize projects, and save facts in `Memory.md`. Alongside running routines across your folder, Orbs can also help you customize Noura by creating new plugins for your workspace. Install and review any generated plugin in **Settings > Plugins** (see [Build a Plugin](/docs/plugins/build/)).

## Create and run an Orb

Enable the **AI** plugin in **Settings > Plugins** and configure at least one provider before running Orbs (see [AI Chat and Providers](/docs/guide/ai-chat/)). Run any Orb manually from the prompt box on **AI > Home**, on a cron schedule, or when a plugin emits an event such as `transcription.finished`.

```yaml
---
id: orb_01jd8x3k9q2m7v4c6b1n0p5r8t
type: orb
tools:
  - tasks__list
  - tasks__create
approval: auto
triggers:
  - schedule 30 8 * * 1-5
  - event transcription.finished
---
Turn meetings into follow-ups. When a transcription ends, create a task for each commitment.
```

You can also store reusable instructions as skills inside `.agents/skills/<name>/` with a `SKILL.md` file declaring `name` and `description`. Toggle each skill on or off under **Settings > Plugins > AI > Skills**. Noura hashes each skill folder with BLAKE3 and flags missing frontmatter, mismatched folder names, symlinks, more than 500 files, or folders over `20 MiB` before loading a skill. Any local or synced change disables that skill until you review and re-enable it.

Each Orb file carries a capability grant signed by one of your devices under `.noura/grants/`. If an edit or plugin widens what an Orb asks to do, Noura pauses the Orb and shows a review dialog listing every addition (`+`) and removal (`-`) until you click **Approve** or **Keep paused**.

> [!TIP] Every file an Orb creates, edits, or deletes is backed up under `.noura/undo`, which stays local and never syncs (pruned after 30 days or past `500 MB`). Click **Undo run** on a finished run to restore unchanged files.

## Approval modes: sandbox vs Full access

Noura’s kernel evaluates every tool call outside the plugin sandbox using the Orb’s approval mode and the tool’s declared effect.

- **Auto (default)**: reads and approved reversible changes run automatically; consequential actions (deletes, writes outside scope, new hosts, instruction surfaces, external calls, undeclared tools, and spend) pause and ask.
- **Ask**: reads run automatically, while every change and consequential action pauses for approval.
- **Full access**: runs reads, reversible changes, and consequential actions without prompting, except **spend**, which always asks.

An Orb that runs commands can also build a plugin and install it with `install_plugin`. In Auto it installs a plugin you ask for in a message without a question, and its thread says what the plugin can do. When a schedule or an event starts the Orb, it asks first if the plugin wants the network, your AI providers, the microphone, other apps or other plugins’ commands, and again when it updates such a plugin. An Orb you limited to some files then also asks before a plugin that would reach the rest.

When an Orb runs shell commands, Noura applies an OS sandbox (Seatbelt on macOS, bubblewrap on Linux, or Windows containers) over staged copy-on-write scratch folders, plus a per-command local egress proxy that checks hosts and IP addresses. Commands run with **Full access** skip that OS sandbox, so grant Full access only to Orbs you trust.

When an action requires confirmation, the approval sheet (and the **Waiting for you** list on **AI > Home** and on the **Files** home page) focuses **Deny** first. Choose **Allow** to approve once, or open its menu for **Allow for this run**, **Allow for 1 hour**, **Allow today**, or **Always allow**.

## Tainted runs and the Rule of Two

An agent creates exfiltration risk when it combines private workspace data, untrusted external content, and outbound communication. Noura tracks taint labels so a run that reads untrusted input pauses before sending workspace text elsewhere.

Noura labels each untrusted result with its source:

- `web`: web searches and fetched pages
- `member`: files last edited by another account in a shared workspace (or with an unknown author when other members exist)
- `plugin` and `mcp`: plugin and MCP tool outputs
- `command`: commands that reached the network, ran unsandboxed or with Full access, or staged a labelled file
- `download`: files downloaded by a networked command or the browser
- `browser`: browser snapshots, screenshots, and page text

Once a run is tainted, Noura pauses and asks before taking these actions:

- Opening an unseen URL, or a URL that carries workspace text
- Running a web search whose query carries workspace text
- Typing, filling, or uploading workspace text in a browser
- Calling a networked plugin or MCP tool with workspace text
- Connecting a command to a new host
- Writing to memory outside the Orb’s folder
- Copying text into a file visible to more members

The approval sheet highlights matching stretches of 12 or more normalized characters, names the private source file, and names what tainted the run.

> [!IMPORTANT] Rule of Two taint tracking narrows exfiltration risk but isn’t a complete barrier. A run that hasn’t read untrusted content yet could still be steered by hostile text inside your own notes, and matching heuristics can miss secrets split into tiny pieces. Keep **Ask** mode enabled for sensitive workspaces.

## Budgets, triggers, and stopping runs

Guardrails keep scheduled and runaway runs bounded:

- **Per-run budgets**: runs pause after 50 answers, 30 minutes of work (2 hours for triggered runs), 2,000,000 tokens read, 200,000 tokens written, or 3 denials in a row. Click **Continue** to grant another budget cycle.
- **Trigger limits**: triggers start at most 20 runs per Orb per hour. After 7 days of inactivity, Noura pauses all Orb triggers until you respond.
- **Emergency stop**: click **Stop all Orbs** under **Settings > Plugins > AI** to revoke every Orb grant at once.

If your computer turns off overnight, paid sync plans offer **Keep Orbs running** under **Settings > Plugins > AI > Keep running** (which runs Orbs on Noura’s servers using opaque 45-second leases while your computers are off), or you can pair an always-on computer with **Add runner** and compare its 8-digit pairing code.

## Next steps

Connect providers, trigger Orbs after meetings, or inspect the underlying threat model.

- Set up providers and plain chats in [AI Chat and Providers](/docs/guide/ai-chat/).
- Trigger Orbs from `transcription.finished` in [Meeting Transcription](/docs/guide/meeting-transcription/).
- Understand plugin capability rules in [Plugins Overview](/docs/plugins/overview/) and [Architecture and Security](/docs/reference/architecture-and-security/).
