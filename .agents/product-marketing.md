# Product Marketing Context

**Document version:** v6
**Last updated:** 2026-12-21

## Product Overview

**One-liner:** The open workspace for teams and AI agents.

**Architecture summary:** A tiny Rust core. Everything else is a plugin.

**What it does:** Noura is the open shared brain for your team and your AI agents. It is an MIT open-source, local-first desktop workspace where notes, docs, tasks, projects, calendars, voice recordings, transcripts, chats, and long-running agents all live as ordinary Markdown files in one folder you own. Seven built-in WebAssembly plugins ship in v0.7.0: Tasks, Projects, Calendar, Dictation, Meeting Transcription, Chat (interactive sandboxed Pi-style harness), and Orbs (proactive long-running autonomous agents). Both Chat and Orbs connect to external tools over outbound Code Mode MCP, while external coding agents connect into your workspace through Noura's built-in inbound MCP server. Users and teams can customize Noura by installing community plugins, writing WebAssembly plugins in Rust or TypeScript, or asking Chat to build and compile new sandboxed plugins offline with zero developer setup (`componentize-qjs`). On the same plugin boundary, Noura is designed to expand toward native team communication plugins (such as team chat and calls) living in the same open folder.

**Product category:** Open, local-first collaborative workspace and AI agent software (shared brain for teams and long-running agents).

**Product type:** Native desktop application (Rust + egui, macOS / Windows / Linux) with optional zero-knowledge end-to-end encrypted sync (MIT-licensed client and server) and remote mobile Orb control.

**Business model & pricing:**

- **Desktop app:** Free forever and MIT open source (macOS, Windows, Linux). Works offline with no account. BYOK (300+ providers), ChatGPT Plus/Pro sign-in, and local Ollama models carry zero AI credit markup from Noura.
- **Hosted E2EE Sync (Free):** $0, 100 MB, 1 workspace, up to 4 members, 5 MB max file, unlimited devices.
- **Hosted E2EE Sync (Standard):** $4/mo billed yearly ($48/yr) or $5/mo monthly, 1 GB, 1 workspace, up to 20 members, 5 MB max file, unlimited devices.
- **Hosted E2EE Sync (Plus):** $8/mo billed yearly ($96/yr) or $10/mo monthly, 10 GB, 10 workspaces, up to 20 members, 200 MB max file, unlimited devices (100 GB storage upgrade add-on: +$8/mo yearly or +$10/mo monthly).
- **Self-hosted sync:** MIT-licensed sync server deployable on SQLite or PostgreSQL at no license cost.

## Product DNA

1. **One open shared brain you own forever**
   Closed cloud workspaces lock company knowledge, decisions, and agent memory inside proprietary databases you only rent. Noura keeps your entire team or personal workspace as plain Markdown files in one folder on disk under the MIT license. Sync with zero-knowledge end-to-end encryption for up to 20 members, self-host the MIT sync server, or work completely offline. Delete the local search cache (`index.sqlite`) at any time and Noura rebuilds the exact same state from your files.
2. **Everything is Markdown, so AI agents work across all of it**
   Because every note, task, project, calendar event, call transcript, and agent memory file is plain Markdown in one folder, AI works in its native medium across your entire operation. Agents read your real context directly, create and assign tasks, update project docs, track commitments from calls, and store persistent memory in plain Markdown you can inspect or move anytime.
3. **Interactive Chat and long-running autonomous Orbs, sandboxed locally**
   In v0.7.0, **Chat** and **Orbs** are distinct built-in plugins with clear roles:
   - **Chat** is an interactive, sandboxed Pi-style harness operating directly on your workspace folder with shell commands, bundled docs, outbound Code Mode MCP, and self-extension proposals.
   - **Orbs** are proactive, long-running autonomous agents defined as Markdown files. They run on schedules, react to file watchers and workspace events (such as finished transcriptions), keep persistent Markdown memory, execute commands inside an OS sandbox, enforce Rule of Two taint tracking, pause behind device-signed approval gates before risky or external actions, and support remote review and control from mobile.
   Both run with your own API keys (stored in your OS keychain), a ChatGPT Plus/Pro subscription, or local Ollama models, with zero metered AI credit tax from Noura.
4. **Everything is a plugin (and AI can build new ones offline)**
   Files, workspace safety, search indexing, speech capture, and the Markdown editor form a tiny Rust core. Everything else is a sandboxed WebAssembly plugin running in Wasmtime on the same WIT capability boundary. Tasks, Projects, Calendar, Dictation, Meeting Transcription, Chat, and Orbs ship built in, and every one is optional and replaceable per folder. Non-developers can describe any tool or app they want in Chat, and Noura writes, compiles offline via `componentize-qjs` with zero developer prerequisites, and installs a sandboxed plugin that works right away. Noura asks first when the plugin wants the network, AI providers, the microphone or other apps. Turning on a plugin equips both humans (native views) and AI (approval-checked tools) for that folder.
5. **Two-way MCP for an open tool ecosystem**
   Outbound **Code Mode MCP** lets Chat and Orbs discover and call external work tools on demand without dumping giant tool schemas into context. Inbound **MCP server** (`noura mcp` / `noura-mcp`) exposes the same core and enabled plugin services to external coding agents and desktop assistants.
6. **Clear roadmap toward a full open company workspace**
   Start simple with plain Markdown notes on day one, activate built-in plugins for team work and autonomous Orbs today, and grow toward future community or native plugins (including Slack-style team chat, calls, CRMs, Pomodoro timers, and internal company tools) storing their durable state as plain Markdown in the same folder. Always state honestly that native team communication plugins are part of the extensible plugin vision, not shipped today.

## Target Audiences & Personas (Priority Order)

| Priority | Audience | Primary use case | Core value | Recommended plugins |
| --- | --- | --- | --- | --- |
| 1 | **Small businesses & AI-native teams (up to 20 members)** | Shared company brain: docs, client briefs, tasks, project boards, calendars, call transcripts, and scheduled Orbs running recurring ops | One open workspace replacing multiple per-seat cloud apps from $4/mo per account (not per seat) with zero-knowledge E2EE sync, MIT self-hosting, plain Markdown ownership, and sandboxed BYOK Orbs with zero metered credit tax | Tasks, Projects, Calendar, Chat, Orbs, Transcription, custom plugins |
| 2 | **Developers & AI builders** | Git-friendly Markdown folders, two-way MCP (Code Mode outbound + `noura-mcp` inbound), sandboxed shell harnesses, and custom Wasm plugins (Rust, TypeScript, or AI-built via `componentize-qjs`) | Inspectable plain-file format, OS-sandboxed agent execution, device-signed grants, MIT Rust core, and a composable plugin boundary | Chat, Orbs, MCP, Tasks, Projects, custom Wasm plugins |
| 3 | **Solo founders, writers & researchers** | Long-lived personal second brain, reference PDFs, local voice dictation, and personal Orbs handling daily briefings and triage | Plain Markdown archive readable in any editor 10+ years from now, offline-first ownership, and local or BYOK agents you control | Tasks, Calendar, Dictation, Chat, Orbs (optional Ollama) |
| 4 | **Students** | Course notes beside syllabus PDFs, offline lecture transcription, exam deadlines, and 4-person group projects | Free ($0) offline workspace on macOS, Windows, and Linux plus Free E2EE sync (4 members) with portable files kept after graduation | Tasks, Calendar, Transcription, Chat (optional) |

## Competitive Landscape (Internal Reference Only)

*Strictly for internal strategy, positioning decisions, and dedicated comparison blog posts. NEVER mention any competitor name on public marketing pages (homepage, `/product/*`, `/solutions/*`, `/about/`, `/pricing/`), UI copy, or product docs.*

- **Notion (direct, cloud team workspace with Custom Agents):** In 2026, Notion actively markets *"A shared brain for your team and agents"* and ships Custom Agents. Never claim cloud workspaces lack agents. Notion falls short for Noura's audience because: (1) all company knowledge and agent state live in an unencrypted proprietary cloud database with painful export lock-in; (2) teams pay high per-seat pricing ($20/seat+) plus metered AI credit fees; (3) users cannot run local models, self-host, or work offline on plain local files. **Noura's real win:** an open Markdown shared brain you own forever, zero-knowledge E2EE or self-hosted sync priced per account (up to 20 members), and locally sandboxed BYOK/Ollama Orbs with zero metered credit tax.
- **Obsidian (secondary, solo local Markdown vault):** Strong local Markdown foundation for individual PKM, but closed-source, solo-first, and lacks first-party team sync ergonomics, native Tasks, Projects, Calendar, and Voice tools out of the box, and a built-in sandboxed long-running agent runtime with device-signed approvals. **Noura's real win:** MIT open source from desktop to sync server, native Rust performance, built-in team tools and E2EE collaboration up to 20 members, plus first-party Chat, Orbs, and two-way MCP on the same folder.
- **Grok Bot, Meta Muse, and Claude Duet (indirect, cloud-hosted agent workspaces):** Run persistent AI agents inside vendor-managed cloud VMs that hold your plaintext files, credentials, and business context on someone else's servers. **Noura's real win:** local-first plain Markdown files on your own machines, OS-sandboxed command execution, Rule of Two taint protection, device-signed capability grants, OS keychain secrets, and full choice of cloud or offline Ollama models.

## Core Differentiation & Messaging Pillars

1. **You own the shared brain forever:** Plain Markdown files on disk under MIT, offline-first, synced with zero-knowledge E2EE or self-hosted. Move every note, task, project, and agent memory file anytime.
2. **Long-running AI agents (Orbs) with zero credit tax:** Orbs work directly on your open folder on schedules or file events, run commands inside an OS sandbox, connect to external tools via Code Mode MCP, pause for device-signed approvals before risky actions, and run on your own API keys or local Ollama models with no per-action markup.
3. **One modular app, expandable by you or by AI:** Start clean with Notes, enable Tasks, Projects, Calendar, Voice, Chat, and Orbs per folder, or ask Chat to build and install a new sandboxed plugin offline with zero developer setup. Built on a plugin boundary that can grow toward native team communication plugins over time.
4. **Team-ready without per-seat inflation:** Hosted E2EE sync starts at $0 (up to 4 members) and $4/mo billed yearly for up to 20 members under one owner plan, or $0 license cost when self-hosted.

## Messaging & Brand Voice Rules

- **Never name competitors in public marketing copy or docs:** Outside dedicated comparison blog posts, never mention competing products by name. Refer to alternatives generically as "closed cloud workspaces", "proprietary databases", "per-seat cloud tools", or "vendor cloud VMs".
- **Never claim cloud tools lack agents:** Lead with Noura's verifiable advantages: open Markdown file ownership forever, zero-knowledge E2EE or self-hosted sync, local OS-sandboxed Orbs with device-signed approvals, and BYOK/local models with zero metered AI credit tax.
- **Be honest about shipped vs. extensible vision:** Clearly distinguish the built-in plugins that ship today (Tasks, Projects, Calendar, Dictation, Meeting Transcription, Chat, Orbs) from future/extensible possibilities on the same plugin boundary (team chat, calls, CRMs, Pomodoro timers, custom internal tools). Never claim native Slack-style team chat is already shipped.
- **No internal plumbing on everyday marketing pages:** Keep `Wasmtime`, `WIT`, `SQLite`, `YAML`, `frontmatter`, `WYSIWYG`, `componentize-qjs`, and `Rebuildable index` out of everyday landing, product overview, solution, about, and pricing copy. State the user outcome instead, and keep technical specs in `/docs/` and developer references.
- **Outcome-first hierarchy:** Lead with what teams and builders achieve (one shared brain, delegating recurring work to Orbs, owning every file, building custom tools and apps) rather than isolated PKM features like a search bar.
- **Words to avoid ("workflow" / "workflows", "Wasm" / "WebAssembly" as a feature pitch):**
  - Never use "workflow" or "workflows" (or FR "flux de travail" / "flux", ES "flujo de trabajo" / "flujo") in public copy. It makes Noura sound narrow. Plugins can build anything (a Pomodoro timer, a meditation app, a CRM, team chat, or internal company tools). Use concrete words instead: "tool", "app", "anything", "use case", "setup", "routine", or "way you work".
  - Never pitch "Wasm" or "WebAssembly" as a user-facing feature in marketing headlines, cards, or copy. It is an implementation detail and sounds slower than native Rust. Say "sandboxed plugins", "Rust and TypeScript plugins", or "native Rust" instead, and keep technical runtime specs inside `/docs/`.
- **No sparkle icons anywhere:** Never use sparkle or star-sparkle icons anywhere in the product or website. Use the Noura Orb icon (`orb.svelte`) or crisp geometric UI elements instead.
- **Plain, human prose (zero AI tells):** Follow `/copywriting` (including `references/ai-tells.md`) and `/humanizer` on every public string across EN, FR, and ES. Ban contrast reveals ("it's not X, it's Y", "not just X, but Y"), negation lists ("no X, no Y, no Z"), em dashes in headlines/subheads/short copy, trailing comma pile-ons, rhetorical self-answers, and buzzwords (`seamless`, `robust`, `powerful`, `unlock`, `streamline`, `reimagined`).
- **Idiomatic localization:** Write natural English, Canadian French (`fr-CA`), and Spanish (`es`), never clunky word-for-word translations.
- **Brand name casing:** Always capitalize **Noura** in prose, headings, page titles, buttons, alt text, legal pages, and documentation. Reserve lowercase **`noura`** only for technical identifiers (URLs like `noura.app`, CLI commands like `cd noura`, paths like `.noura/`, package names like `@nouraapp/*`).
- **No all-caps styling:** Never use CSS `uppercase` transforms or all-caps headings or labels anywhere on the website.
- **UI copy:** Follow "Interface Design and Copy" in `AGENTS.md`: an interface that explains itself, short labels, and a description line only for a consequence such as data leaving the device or an action the user didn't prompt.
- **Honest disclosures:** Always state early-alpha backup advice for installers, explicit approval vs. autonomous Orbs and unprompted inbound MCP behavior, data sent to chosen cloud AI providers vs. local Ollama, and zero tracking cookies on the website.

## Changelog

- v6 (2026-12-21): Repositioned around "The open workspace for teams and AI agents" as an open Markdown shared brain; reordered audience priorities (small businesses & AI-native teams first, developers second, solo third, students fourth); added v0.7.0 Chat vs. Orbs split, outbound Code Mode MCP + inbound MCP server, offline AI plugin creation (`componentize-qjs`), honest roadmap framing for future team communication plugins, internal 2026 competitive landscape, and strict no-sparkle / no-AI-tells rules.
- v5 (2026-12-18): Corrected Free and Standard hosted sync max file size to 5 MB; added the four core positioning pillars (open brain for personal life or company, everything-is-Markdown AI advantage, one app expanding via plugins with honest shipped-vs-extensible framing, and Orbs helping build new plugins); removed em dashes and tightened voice rules.
- v4 (2026-12-11): Pointed the UI copy rule at "Interface Design and Copy" in `AGENTS.md`.
- v3 (2026-12-06): Added brand casing rule: capitalize `Noura` everywhere in prose, headings, and titles; reserve lowercase `noura` for logo wordmarks and technical identifiers.
- v2 (2026-12-05): Added no all-caps typography rule, removed internal plumbing jargon from everyday marketing copy, and codified `"Everything is a plugin."` plus `/copywriting` self-checks.
- v1 (2026-12-05): Initial product DNA and positioning context.
