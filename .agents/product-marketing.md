# Product Marketing Context

**Document version:** v5
**Last updated:** 2026-12-18

## Product Overview

**One-liner:** The open workspace for humans and AI.

**Architecture summary:** A tiny Rust core. Everything else is a plugin.

**What it does:** Noura is the open brain for your personal life or your company. It is an open-source (MIT), local-first desktop workspace that starts as a native WYSIWYG Markdown notes app and grows per folder through WebAssembly plugins. Six built-in plugins ship today for Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI (chat and Orbs). Community, custom, or Orb-built plugins can add whatever else you need, such as Pomodoro timers, team chat, calls, CRMs, or internal company tools. Every piece of work lives as ordinary Markdown and YAML files in one folder you own, readable outside Noura, offline by default, and directly manageable by AI in that same folder.

**Product category:** Open, local-first workspace for humans and AI (personal second brains and company workspaces).

**Product type:** Native desktop application (Rust + egui, macOS / Windows / Linux) with optional end-to-end encrypted sync service (MIT-licensed client and server).

**Business model & pricing:**

- **Desktop app:** Free and MIT open source (macOS, Windows, Linux). Works offline with no account.
- **Hosted E2EE Sync (Free):** \$0, 100 MB, 1 workspace, up to 4 members, 5 MB max file.
- **Hosted E2EE Sync (Standard):** \$4/mo billed yearly (\$5/mo monthly), 1 GB, 1 workspace, up to 20 members, 5 MB max file.
- **Hosted E2EE Sync (Plus):** \$8/mo billed yearly (\$10/mo monthly), 10 GB, 10 workspaces, up to 20 members, 200 MB max file (100 GB upgrade add-on: +\$8/mo yearly or +\$10/mo monthly).
- **Self-hosted sync:** MIT-licensed sync server deployable on SQLite or PostgreSQL at no license cost.

## Product DNA

1. **The open brain for your life or company**
   Closed-source, closed-format workspaces lock personal second brains and company knowledge inside proprietary clouds and databases. Noura is the open alternative: MIT-licensed, local-first, and stored as plain Markdown files in a single folder you own. Delete the SQLite search index at any time and Noura rebuilds it from disk. Both the desktop app and the sync server are open source under the MIT license.
2. **Everything is Markdown, and AI is great at Markdown**
   This is Noura's biggest selling point. Because every note, task, project, document, transcript, and plugin stores its state as plain Markdown in one folder, AI works in its native medium across your entire second brain or company. AI can create and assign tasks, write and update documentation, organize projects, save things you want it to remember, and manage your workspace directly in that folder.
3. **One app to do it all, because everything is a plugin**
   Files, workspace safety, search indexing, and the WYSIWYG Markdown editor form a small Rust core. Everything else is a WebAssembly plugin running inside Wasmtime on the same WIT capability boundary. Tasks, Projects, Calendar, Dictation, Meeting Transcription, and AI are the six built-in plugins that ship today, and every one is optional and replaceable per workspace. On the same foundation, community and custom plugins can expand one app to cover Pomodoro timers, team chat, calls, CRMs, or internal tools. Every plugin stores durable state as Markdown in the same folder. Turning on a plugin equips both the human (native desktop views) and AI (approval-checked tools) for that folder.
4. **Orbs can help customize Noura by building new plugins**
   Orbs are Markdown-defined AI routines that run on schedules, on events, or on demand across your folder. Alongside managing tasks, updating docs, and saving memory, Orbs can help you customize Noura by building new plugins for your workspace.
5. **Fast start in plain notes, ready to expand**
   Open any folder and start writing notes right away in a visual Markdown editor. Keep a folder focused on writing, enable the six built-in plugins for daily work, or add new plugins as your personal system or company grows.

## Target Audiences & Personas

| Audience | Primary use case | Core value | Recommended plugins |
| --- | --- | --- | --- |
| **Students** | Course notes beside syllabus PDFs, lecture audio, exam deadlines, 4-person group projects | Offline `$0` workspace on any laptop + Free E2EE sync (`4` members) with portable files kept after graduation | Tasks, Calendar, Transcription, AI (optional) |
| **Small businesses and teams (up to 20 members)** | Company brain: client briefs, documentation, meeting notes, project boards, schedules, team routines, custom internal tools | One open workspace replacing multiple per-seat tools from `\$4/mo` per person yearly with zero-knowledge sync, MIT self-hosting, and AI that manages tasks and docs in plain Markdown | Projects, Tasks, Calendar, AI & Orbs, Transcription, custom plugins |
| **Solo writers & researchers** | Long-lived personal second brain, reference PDFs, offline voice drafting | Plain Markdown archive readable in any editor 10+ years from now with local-first ownership | Dictation, Calendar, optional AI/Ollama |
| **Developers & AI builders (early adopters)** | Git-friendly Markdown folders, external AI agents, custom Wasm plugins (built by hand or with Orbs) | Inspectable plain-file format, MCP parity over the same Rust services, TS and Rust Wasm plugin SDK, MIT core | MCP, Wasm plugins (TS/Rust), AI & Orbs |

## Positioning & Reference Mental Models

*Internal positioning synthesis for consistency across docs and website. Never name competitors anywhere in this file, in documentation, or in public copy.*

- **Open brain vs. closed-format workspaces:** Closed-source, closed-format tools trap personal notes and company knowledge in vendor clouds and proprietary schemas. Noura stores your entire personal second brain or company workspace as plain Markdown in one folder under the MIT license.
- **Markdown-native AI advantage:** AI models read, edit, and write Markdown reliably. Putting notes, tasks, projects, docs, transcripts, and plugin data into one plain-Markdown folder lets AI manage your personal life or company in one place: creating and assigning tasks, updating documentation, remembering details you save for it, and organizing projects.
- **One app that grows through plugins (shipped vs. extensible):** Be honest about what ships today vs. what plugins can add. Six built-in plugins ship out of the box (Tasks, Projects, Calendar, Dictation, Meeting Transcription, AI). Because everything beyond files and the editor is a WebAssembly plugin on the same WIT boundary, one app can grow to include Pomodoro timers, team chat, calls, CRMs, or custom company tools. Every plugin stores its durable state as Markdown in the same folder.
- **Self-customizing workspace with Orbs:** Non-developers and teams can use Orbs to run workspace routines and to help build new plugins that fit how they work, while developers can author WebAssembly plugins directly in TypeScript or Rust.
- **Familiar note-taking on day one:** Start by opening a folder and writing in a visual Markdown editor. Built-in plugins provide ready-to-use views through toggle switches in **Settings > Plugins**, with each plugin optional and replaceable per folder.

## Messaging & Brand Voice Rules

- **Never name competitors:** Never mention competing apps or products anywhere in public copy, docs, or this repository. Frame alternatives generically as "closed-source, closed-format workspaces", "team chat", "all-in-one company workspaces", or "proprietary clouds".
- **Be honest about shipped vs. extensible:** Clearly distinguish the six built-in plugins that ship today (Tasks, Projects, Calendar, Dictation, Meeting Transcription, AI) from examples of what community, custom, or Orb-built plugins can add (Pomodoro timers, team chat, calls, CRMs, custom internal tools).
- **Technical balance:** Use `"A tiny Rust core. Everything else is a plugin."` sparingly (Product overview, Plugins context) so early technical adopters spot the foundation right away, and keep everyday pages focused on user outcomes.
- **Signature homepage architecture line:** Use `"Everything is a plugin."` as the homepage headline for Noura's plugin model, reinforcing modular composability for everyday work.
- **Plain, direct prose:** Write concrete claims anchored in shipped repository behavior. Avoid AI writing tells (contrast reveals, negation stacks, em dashes, trailing comma pile-ons, and stock buzzwords). Run the `/copywriting` self-check on all public copy.
- **No internal plumbing on everyday pages:** Keep internal implementation terms (`Rebuildable index`, `YAML`, `SQLite FTS`, `frontmatter`, `WYSIWYG`) out of landing-page and everyday overview pitches; state the user outcome instead, and keep technical specs on developer and self-hosting docs.
- **Brand name casing:** Always capitalize **Noura** in prose, headings, page titles, buttons, alt text, legal pages, and documentation. Keep lowercase **`noura`** only in logo/wordmark lockups (the website top-left header and footer wordmarks) and technical identifiers (URLs like `noura.app`, CLI commands like `cd noura`, paths like `.noura/`, package names like `@noura/*`).
- **No all-caps styling:** Never use CSS `uppercase` transforms or all-caps headings or labels anywhere on the website.
- **UI copy:** Follow "Interface Design and Copy" in `AGENTS.md`: an interface that explains itself, short labels, and a description line only for a consequence such as data leaving the device or an action the user didn't prompt.
- **Honest disclosures:** Always state alpha backup advice for installers, explicit approval vs. autonomous Orbs and unprompted MCP behavior, local-core AI data transmission to the chosen provider, and zero tracking cookies on the website.

## Changelog

- v5 (2026-12-18): Corrected Free and Standard hosted sync max file size to 5 MB; added the four core positioning pillars (open brain for personal life or company, everything-is-Markdown AI advantage, one app expanding via plugins with honest shipped-vs-extensible framing, and Orbs helping build new plugins); removed em dashes and tightened voice rules.
- v4 (2026-12-11): Pointed the UI copy rule at "Interface Design and Copy" in `AGENTS.md`.
- v3 (2026-12-06): Added brand casing rule: capitalize `Noura` everywhere in prose, headings, and titles; reserve lowercase `noura` for logo wordmarks and technical identifiers.
- v2 (2026-12-05): Added no all-caps typography rule, removed internal plumbing jargon from everyday marketing copy, and codified `"Everything is a plugin."` plus `/copywriting` self-checks.
- v1 (2026-12-05): Initial product DNA and positioning context.
