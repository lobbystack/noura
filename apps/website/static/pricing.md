# Noura Pricing Specification

> Machine-readable pricing and plan specification for Noura (https://noura.app/pricing/).

- **Last updated:** 2026-12-06
- **Currency:** USD (all hosted sync prices listed in US dollars, before applicable taxes)
- **Seller:** Lobbystack Inc. (Québec, Canada) · hello@noura.app
- **Merchant of Record:** Polar (handles checkout, taxes, and invoices)
- **Desktop App License:** MIT (free forever, no account required)
- **Sync Server License:** MIT (free to self-host on SQLite or PostgreSQL)

## Desktop Application (Local-First)

- **Price:** $0 (free forever, MIT open source)
- **Account required:** No
- **Platforms:** macOS (Apple silicon & Intel), Windows (10 & 11), Linux (AppImage & `.deb`)
- **Included features:** Plain Markdown WYSIWYG editor, unlimited local workspaces and folders, instant full-text search, all 6 first-party WebAssembly plugins (`Tasks`, `Projects`, `Calendar`, `AI`, `Dictation`, `Transcription`), local on-device speech-to-text, BYOK AI providers (OpenAI, Anthropic, Gemini, OpenRouter, Ollama, custom OpenAI-compatible), scheduled AI Orbs, and built-in MCP server (`noura-mcp`).

## Optional Hosted End-to-End Encrypted Sync Plans

All hosted sync plans include zero-knowledge end-to-end encryption (plaintext never reaches Noura servers), unlimited linked devices per account, real-time collaborative editing, and encrypted file attachments.

| Plan | Yearly Billing | Monthly Billing | Synced Workspaces | Encrypted Storage | Largest Single File | Members per Workspace | Devices | End-to-End Encryption |
| :-- | :-- | :-- | :-- | :-- | :-- | :-- | :-- | :-- |
| **Free** | $0/yr ($0/mo) | $0/mo | 1 | 100 MB | 5 MB | Up to 4 | Unlimited | Included |
| **Standard** | $48/yr ($4/mo) | $5/mo | 1 | 1 GB | 5 MB | Up to 20 | Unlimited | Included |
| **Plus (10 GB)** | $96/yr ($8/mo) | $10/mo | 10 | 10 GB | 200 MB | Up to 20 | Unlimited | Included |
| **Plus (100 GB)** | $192/yr ($16/mo) | $20/mo | 10 | 100 GB | 200 MB | Up to 20 | Unlimited | Included |

### Plan Notes

- **Per-account pricing, not per-seat:** Sync plans are billed per workspace owner account rather than charging per workspace member seat. A workspace owner on Standard or Plus can share a synced workspace with up to 20 members.
- **Plus 100 GB storage option:** Replaces Plus's default 10 GB storage limit with 100 GB for $16/mo billed yearly ($192/yr) or $20/mo billed monthly.
- **No AI usage markup:** Noura does not resell or mark up AI tokens. Users connect their own API keys (stored in the operating system credential store) or run local models via Ollama.

## Self-Hosted Sync Server

- **Price:** $0 (MIT license; pay only for your own infrastructure)
- **Backends:** SQLite or PostgreSQL
- **Encryption:** Same end-to-end encrypted sync protocol as hosted sync
- **Documentation:** https://github.com/lobbystack/noura/blob/main/docs/self-hosting.md

## Billing, Refunds, and Cancellation

- **Refund window:** 14-day full refund on initial subscription purchases.
- **Cancellation:** Cancel anytime from account settings; local workspace files always remain on your computer and stay editable offline even if you stop syncing.
- **Québec Consumer Protection:** Customers in Québec benefit from statutory cancellation and pro-rated refund protections under Québec's Consumer Protection Act.
- **Hosting infrastructure:** Hosted sync servers run on OVHcloud US in Vint Hill, Virginia, storing ciphertext only.
- **Full terms:** https://noura.app/terms/ (English) · https://noura.app/fr/terms/ (French)
- **Privacy policy:** https://noura.app/privacy/ (English) · https://noura.app/fr/privacy/ (French)
