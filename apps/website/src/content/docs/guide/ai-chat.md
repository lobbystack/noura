---
title: AI Chat and Providers
navLabel: AI Chat & Providers
description: Enable the Chat plugin, connect 300+ cloud providers, ChatGPT Plus or Pro, or Ollama, configure web search, and manage chat approval modes.
tab: guide
group: AI & Orbs
order: 9
contentType: How-to
---

The **Chat** and **Orbs** plugins add workspace chat and Orbs to Noura. Because your entire personal second brain or company workspace lives as plain Markdown in one folder, AI works in the format it handles best. Right inside that folder, AI can create and assign tasks, write and update documentation, organize projects, save things you want it to remember, and help customize Noura with new plugins.

Connect an API key from over 300 text-capable providers bundled from `models.dev`, sign in with a ChatGPT Plus or Pro plan, or run local models offline through Ollama or an OpenAI-compatible server. API keys stay inside your operating system credential store, and Noura’s kernel checks every tool call outside the plugin sandbox.

## Enable the Chat plugin

New workspaces keep the **Chat** and **Orbs** plugins turned off so Noura never sends workspace content to a provider before you configure one.

1. Open **Settings > Plugins**.
2. Toggle **Chat** on for the current workspace.
3. Select **Chat** inside **Settings > Plugins** to configure providers, enabled models, and web search. Skills and Orb controls are under **Orbs**.

All AI settings live under **Settings > Plugins > Chat** and **Settings > Plugins > Orbs**.

## Connect an AI provider

### Use a cloud provider key

Noura bundles the `models.dev` catalog with 303 text-capable providers. Eleven native providers appear first: **Anthropic**, **Cohere**, **DeepSeek**, **Fireworks AI**, **Google Gemini**, **Groq**, **Mistral**, **OpenAI**, **OpenRouter**, **Together AI**, and **xAI**.

1. Open **Settings > Plugins > Chat**.
2. Type a name into **Search providers** (or pick a featured row) and click the row to expand it.
3. Paste your key (for example, `your_api_key_here`) into **API key** and click **Save key**.
4. Scroll to **Models**, expand your provider, and toggle the models you want available in pickers. Click the **More** button on a provider row to **Turn all on** or **Turn all off**.

Noura saves keys directly in your operating system keychain or credential store. Keys never appear in Markdown files, SQLite indexes, logs, or sync snapshots.

### Continue with ChatGPT Plus or Pro

If you already have a ChatGPT Plus or Pro subscription, you can use it instead of an OpenAI API key.

1. Open **Settings > Plugins > Chat** and expand **OpenAI**.
2. Click **Sign in with ChatGPT**.
3. Complete the sign-in flow in your browser. Noura marks the row with **ChatGPT plan** and notifies you once that requests count toward your plan.

Use **Manage usage** or **Sign out** inside the **OpenAI** row at any time.

### Use Ollama or a custom server

For offline inference or self-hosted endpoints, connect Ollama or any OpenAI-compatible server.

1. Open **Settings > Plugins > Chat** and expand **Local or custom**.
2. Choose **Ollama** or **OpenAI-compatible**.
3. Enter **Address** (leave it blank for Ollama to use `http://localhost:11434/v1/`), enter the **Model** name, and optionally paste an **API key** for custom servers.
4. Click **Save provider**.

When using Ollama, workspace context never leaves your computer.

## Configure web search

Web search is on by default for chats and needs no separate API key. When your provider supports built-in search, Noura uses it; otherwise it falls back to a keyless search pool and lists the sources behind each answer. Toggle **Web search** off under **Settings > Plugins > Chat** to disable web access.

## Chat with your workspace

Open the **Chat** page from the navigation rail to start a chat. Plain chats belong to the default Orb and save as ordinary Markdown files under `Chats/<slug>--<short-id>/chat.md`, with messages stored under `messages/YYYY-MM-DD/chat-message_<ulid>.md`.

Click the Orb name pill at the top of a thread to open its side panel. From there you can switch models, adjust reasoning effort, inspect recent runs and triggers, rename a plain chat, or mark a chat for removal after 30 days (`retention: ephemeral`).

## Approval modes in chat

Noura’s kernel checks every tool call before it runs using what the tool declares and what the call touches, rather than what the model writes.

| Call class | Auto (default) | Ask | Full access |
| --- | --- | --- | --- |
| **Read** | Runs | Runs | Runs |
| **Reversible change** | Runs | Asks | Runs |
| **Consequential** (delete, outside scope, new host, instruction surface, external, undeclared, spend) | Asks | Asks | Runs, except **spend**, which asks |

When an action requires confirmation, the approval sheet (or the **Waiting for you** list on the **Chat** and **Orbs** pages and on the **Files** home page) focuses **Deny** first. Click **Allow** to approve once, or open its menu to choose **Allow for this run**, **Allow for 1 hour**, **Allow today**, or **Always allow** (when an Orb file can store the site or grant).

## Next steps

Automate recurring tasks with file-defined Orbs, or connect external desktop AI clients.

- Create scheduled and event-driven routines in [Orbs](/docs/guide/orbs/).
- Connect external assistants over stdio with [MCP Server](/docs/guide/mcp-server/).
- Read provider security boundaries in [Architecture and Security](/docs/reference/architecture-and-security/).
