# Product Marketing Context

**Document version:** v3
**Last updated:** 2026-12-06

## Product Overview

**One-liner:** The open workspace for humans and AI.

**Architecture summary:** A tiny Rust core. Everything else is a plugin.

**What it does:** Noura is an open-source (MIT), local-first desktop workspace that starts as simple as a native WYSIWYG Markdown notes app and expands per folder with toggleable, replaceable built-in plugins for Tasks, Projects, Calendar, AI & Orbs, Dictation, and Meeting Transcription. Every piece of work lives as ordinary Markdown and YAML files in a folder the user owns—readable without Noura, offline by default, and usable with any chosen AI provider or external MCP client.

**Product category:** Local-first workspace & modular AI workspace (for everyday people and teams).

**Product type:** Native desktop application (Rust + egui, macOS / Windows / Linux) with optional end-to-end encrypted sync service (MIT-licensed client & server).

**Business model & pricing:**

- **Desktop app:** Free and MIT open source (macOS, Windows, Linux). Works offline with no account.
- **Hosted E2EE Sync — Free:** \$0 · 100 MB · 1 workspace · up to 4 members · 25 MB max file.
- **Hosted E2EE Sync — Standard:** \$4/mo billed yearly (\$5/mo monthly) · 1 GB · 1 workspace · up to 20 members · 25 MB max file.
- **Hosted E2EE Sync — Plus:** \$8/mo billed yearly (\$10/mo monthly) · 10 GB · 10 workspaces · up to 20 members · 200 MB max file (100 GB upgrade add-on: +\$8/mo yearly or +\$10/mo monthly).
- **Self-hosted sync:** MIT-licensed sync server deployable on SQLite or PostgreSQL at no license cost.

## Product DNA

1. **Simple WYSIWYG notes on day one**
   Open a folder and start writing notes immediately in a clean visual Markdown editor—no nested block abstractions, database schemas, or setup rituals required before doing useful work.
2. **Strong built-in defaults, optional and replaceable**
   Out of the box, Noura ships pre-built plugins for Tasks, Projects, Calendar, AI chat & Orbs, Dictation, and Transcription so people don't have to assemble basic productivity workflows from scratch. Every built-in workflow can be switched off or swapped per workspace.
3. **Built from plugins, not bolted on**
   Files, workspace safety, search indexing, and the WYSIWYG Markdown editor make up a small Rust core. Tasks, Projects, Calendar, AI, Dictation, and Transcription all ship as first-party WebAssembly plugins running inside Wasmtime on the exact same WIT capability boundary as third-party plugins. There is no privileged internal core—bringing plugin-assembled AI-harness composability to everyday users without a CLI or code. Turning on a plugin equips both the user (native desktop views) and their AI (sandboxed tools) for that folder.
4. **Six disconnected apps converged into one folder**
   Individuals and small organizations typically spread work across six siloed tools with separate accounts, subscriptions, and locked databases: a notes app, a to-do app, a project board, a calendar, a dictation tool, and a meeting recorder—leaving AI blind across tabs. Noura centralizes all six into a single folder where notes, tasks, projects, calendar deadlines, speech transcripts, and AI share context cleanly.
5. **Plain Markdown vault underneath + MIT open source**
   Every note, task, project, Orb, and chat log saves durably to ordinary Markdown files with YAML frontmatter in a folder you choose. Delete the SQLite search index at any time and Noura rebuilds it from disk. Both the desktop app and the sync server are open source under the MIT license.

## Target Audiences & Personas

| Audience | Primary use case | Core value | Recommended plugins |
| --- | --- | --- | --- |
| **Students** | Course notes beside syllabus PDFs, lecture audio, exam deadlines, 4-person group projects | Offline `$0` workspace on any laptop + Free E2EE sync (`4` members) with portable files kept after graduation | Tasks, Calendar, Transcription, AI (optional) |
| **Small businesses (up to 20 members)** | Client briefs, meeting notes, project boards, schedules, team routines | One workspace replacing multiple per-seat tools from `\$4/mo` per person yearly with zero-knowledge sync or MIT self-hosting | Projects, Tasks, Calendar, AI & Orbs, Transcription |
| **Solo writers & researchers** | Long-lived local notes, reference PDFs, offline voice drafting | Archive readable in any editor 10+ years from now; zero cloud lock-in | Dictation, Calendar, optional AI/Ollama |
| **Developers & AI builders (early adopters)** | Git-friendly Markdown folders, external AI agents, custom Wasm extensions | Inspectable plain-file format, MCP parity over the same Rust services, TS & Rust Wasm plugin SDK, MIT core | MCP, Wasm plugins (TS/Rust), AI & Orbs |

## Positioning & Reference Mental Models

*Internal positioning synthesis for consistency across docs and website. Never name competitors in public customer-facing copy.*

- **Clean WYSIWYG simplicity (like native OS notes apps):** Write immediately in a familiar visual note editor—no heavy page/block architecture barrier to getting started.
- **Pre-built workspace defaults without rigid lock-in (unlike complex database/block suites):** Strong ready-to-use Tasks, Projects, and Calendar conventions come pre-assembled out of the box, yet each module stays optional and replaceable per workspace.
- **Every-plugin-as-a-citizen composability (like developer AI harnesses, built for everyone):** Mirrors "everything is a plugin" harness modularity, delivered through ordinary toggle switches and native desktop views so non-developers get composable human + AI workspaces without touching a terminal.
- **Plain Markdown vault ownership, genuinely MIT open source:** Like local-first Markdown vaults, files live on disk and survive without the app—while the entire desktop client and sync server remain permissive MIT open source and assembled from modular plugins rather than bolting extensions onto a closed monolith.
- **All-in-one centralization (Before → After):** Replaces six separate proprietary-database tools (notes, tasks, boards, calendar, dictation, meeting transcription) with one shared plain-file workspace where humans and AI share context.

## Messaging & Brand Voice Rules

- **Technical balance:** Use `"A tiny Rust core. Everything else is a plugin."` sparingly (Product overview, Plugins context) so early technical adopters spot the foundation immediately—do not saturate everyday pages with Rust implementation jargon.
- **No competitor names in public copy:** Show the concrete Before (6 separate apps / locked DBs / manual copying) → After (one Markdown folder + approval-checked AI) rather than naming other apps.
- **Signature homepage architecture line:** Use `"Everything is a plugin."` as the homepage headline for Noura's plugin model, reinforcing plugin-assembled modularity for everyday work.
- **Plain, direct prose:** Concrete claims anchored in shipped repository behavior; zero AI-slop clichés (no contrast reveals, no negation stacks, no em dashes in short copy, no trailing comma pile-ons). Run the `/copywriting` self-check on all public copy.
- **No internal plumbing on everyday pages:** Never pitch internal implementation details (`Rebuildable index`, `YAML`, `SQLite FTS`, `frontmatter`, `WYSIWYG`) as customer features on the landing page or everyday overview pages; translate them into plain user outcomes (keep technical specs strictly on developer/self-hosting docs).
- **Brand name casing:** Always capitalize **Noura** in prose, headings, page titles, buttons, alt text, legal pages, and documentation. Keep lowercase **`noura`** only in logo/wordmark lockups (e.g., the website top-left header and footer wordmarks) and technical identifiers (URLs like `noura.app`, CLI commands like `cd noura`, paths like `.noura/`, package names like `@noura/*`).
- **No ALL CAPS styling:** Never use CSS `uppercase` transforms or ALL CAPS headings/labels anywhere on the website.
- **UI copy:** Follow "Interface Design and Copy" in `AGENTS.md`: a simple interface that explains itself, short labels, and a description line only for a consequence such as data leaving the device or an action the user didn't prompt.
- **Honest disclosures:** Always state alpha backup advice for installers, explicit approval vs. autonomous Orbs / unprompted MCP behavior, local-core AI data transmission to the chosen provider, and zero tracking cookies on the website.

## Changelog

- v4 (2026-12-11) — Pointed the UI copy rule at "Interface Design and Copy" in `AGENTS.md`.
- v3 (2026-12-06) — Added brand casing rule: capitalize `Noura` everywhere in prose/headings/titles; reserve lowercase `noura` for logo wordmarks and technical identifiers.
- v2 (2026-12-05) — Added no-ALL-CAPS typography rule, banned internal plumbing jargon from everyday marketing copy, and codified `"Everything is a plugin."` + `/copywriting` self-checks.
- v1 (2026-12-05) — Initial product DNA and positioning context.
