---
title: AI Chat and Orbs
navLabel: AI & Orbs
description: Connect 300+ cloud providers, Ollama, or ChatGPT Plus or Pro, run file-defined Orbs, and understand approval sheets and tainted-run protections.
tab: guide
group: Intelligence & Voice
order: 5
contentType: How-to
---

The **AI** plugin adds workspace chat and **Orbs**, which are AI routines defined as Markdown files in your workspace folder. Connect an API key from over 300 providers via `models.dev`, run local models with Ollama, or sign in with a ChatGPT Plus or Pro plan. All API keys stay in your operating system credential store, and Noura’s kernel enforces tool approvals outside the plugin sandbox.

## Connect an AI provider

All AI settings live under **Settings > Plugins > AI**, where you manage providers, enabled models, web search, and Orb controls.

### Use a cloud provider key

Noura bundles the `models.dev` catalog with 303 text-capable providers. Eleven native providers appear first: **Anthropic**, **Cohere**, **DeepSeek**, **Fireworks AI**, **Google Gemini**, **Groq**, **Mistral**, **OpenAI**, **OpenRouter**, **Together AI**, and **xAI**.

1. Open **Settings > Plugins > AI**.
2. Type a name into **Search providers** (or pick a featured row) and click the row to expand it.
3. Paste your key (for example, `your_api_key_here`) into **API key** and click **Save key**.
4. Scroll to **Models**, expand your provider, and toggle the models you want available in pickers. Click the **More** button on a provider row to **Turn all on** or **Turn all off**.

Noura saves keys directly in your operating system keychain or credential store. Keys never appear in Markdown files, SQLite indexes, logs, or sync snapshots.

### Continue with ChatGPT Plus or Pro

If you already have a ChatGPT Plus or Pro subscription, you can use it instead of an OpenAI API key.

1. Open **Settings > Plugins > AI** and expand **OpenAI**.
2. Click **Continue with ChatGPT**.
3. Complete the sign-in flow in your browser. Noura marks the row with **ChatGPT plan** and notifies you once that requests count toward your plan.

Use **Manage usage** or **Sign out** inside the **OpenAI** row at any time.

### Use Ollama or a custom server

For offline inference or self-hosted endpoints, connect Ollama or any OpenAI-compatible server.

1. Open **Settings > Plugins > AI** and expand **Local or custom**.
2. Choose **Ollama** or **OpenAI-compatible**.
3. Enter **Address** (leave it blank for Ollama to use `http://localhost:11434/v1/`), enter the **Model** name, and optionally paste an **API key** for custom servers.
4. Click **Save provider**.

When using Ollama, workspace context never leaves your computer.

## Configure web search

Web search is on by default for chats and needs no separate API key. When your provider supports built-in search, Noura uses it; otherwise it falls back to a keyless search pool and lists the sources behind each answer. Toggle **Web search** off under **Settings > Plugins > AI** to disable web access.

## Chat with your workspace

Open the **AI** page from the navigation rail to start on **Home**, where a prompt box runs any Orb and lists active and recent runs from the past week. Plain chats belong to the default Orb and save as ordinary Markdown files in your workspace.

Click the Orb name pill at the top of a thread to open its side panel. From there you can switch models, adjust reasoning effort, inspect recent runs and triggers, rename a plain chat, or mark a chat for removal after 30 days.

## Create and run Orbs

An Orb is an agent defined in a Markdown file that declares its allowed tools, approval mode, and optional triggers. You can run it manually from **Home**, on a cron schedule, or when an event such as `transcription.finished` fires.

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
Turn meetings into follow-ups. When a transcription ends,
create a task for each commitment.
```

You can also add reusable instructions as skills inside `.agents/skills`. Toggle each skill on or off under **Settings > Plugins > AI > Skills**; Noura flags missing frontmatter, mismatched folder names, symlinks, or oversized files before loading a skill.

Each Orb file carries a capability grant signed by one of your devices. If an edit or plugin widens what an Orb asks to do, Noura pauses the Orb and shows a review dialog listing every addition (`+`) and removal (`-`) until you click **Approve** or **Keep paused**.

> [!TIP] Every file an Orb creates, edits, or deletes is recorded in `.noura/undo`, which stays local and never syncs. Click **Undo run** on a finished run to restore unchanged files.

## Approval modes and Rule of Two protections

Noura’s kernel evaluates every tool call before execution based on what the tool declares and what the call touches, never on what the model writes.

| Call class | Auto (default) | Ask | Full access |
| --- | --- | --- | --- |
| **Read** | Runs | Runs | Runs |
| **Reversible change** | Runs | Asks | Runs |
| **Consequential** (delete, outside scope, new host, instruction surface, external, undeclared, spend) | Asks | Asks | Runs, except **spend**, which asks |

When an action requires approval, the approval sheet (or the **Waiting for you** list on **Home** and in the **Inbox**) focuses **Deny** first. Click **Allow** to approve once, or open its menu to choose **Allow for this run**, **Allow for 1 hour**, **Allow today**, or **Always allow** (when an Orb file can store the site or grant).

### Tainted runs and the Rule of Two

An agent becomes dangerous when it combines private workspace data, untrusted external content, and outbound communication. Noura enforces taint tracking so a run that takes in untrusted content can’t quietly send private text elsewhere.

Noura labels each untrusted result with its source:

- `web`: Web searches and fetched pages
- `member`: Files last edited by another account in a shared workspace (or with an unknown author when other members exist)
- `plugin` and `mcp`: Plugin and MCP tool outputs
- `command`: Commands that reached the network, ran unsandboxed or with Full access, or staged a labelled file
- `download`: Files downloaded by a networked command or the browser
- `browser`: Browser snapshots, screenshots, and page text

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

## Budgets, triggers, and stopping Orbs

Guardrails keep scheduled and runaway runs bounded without babysitting:

- **Per-run budgets**: Runs pause after 50 answers, 30 minutes of work (2 hours for triggered runs), 2,000,000 tokens read, 200,000 tokens written, or 3 denials in a row. Click **Continue** to grant another budget cycle.
- **Trigger limits**: Triggers start at most 20 runs per Orb per hour. After 7 days of inactivity, Noura pauses all Orb triggers until you respond.
- **Emergency stop**: Click **Stop all Orbs** under **Settings > Plugins > AI** to revoke every Orb grant at once.

For computers that turn off overnight, paid sync plans offer **Keep Orbs running** under **Settings > Plugins > AI > Keep running** (which runs Orbs on Noura’s servers when your computers are off), or you can pair an always-on machine with **Add runner** and compare its 8-digit pairing code.

## Next steps

Explore external tool access, meeting triggers, and the full security model below.

- Connect external assistants to your workspace with [MCP Server](/docs/developers/mcp-server/).
- Trigger an Orb after every call using [Dictation and Meeting Transcription](/docs/guide/dictation-and-transcription/).
- Read the full threat model and sandbox notes in [Architecture and Security](/docs/developers/architecture-and-security/).
