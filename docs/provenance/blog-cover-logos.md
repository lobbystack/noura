# Simple Icons brand marks for blog covers

The blog cover generator renders comparison thumbnails with brand marks for Obsidian, Notion, Joplin, Logseq, Trilium, ClickUp, Evernote, Anytype, AFFiNE, and Notesnook from Simple Icons, alongside official brand marks for Craft, OneNote, Apple Notes, Capacities, Bear, Typora, AppFlowy, UpNote, and Standard Notes.

## Source

- Repository: https://github.com/simple-icons/simple-icons
- Tag: `16.41.0`, commit `985fc8957a7caa1924d98da6c68887b68f1afa85`
- License: CC0 1.0 Universal, from `LICENSE.md` at that commit
- Source paths and SHA-256 digests:
  - `icons/obsidian.svg`: `ceee016a3e7afcfa931e19b3dfa9eb26685fc8a9b4f177ff921e358d628abb33`
  - `icons/notion.svg`: `b17d2a2b592a06252efef522d5205f0c7a958f748d40df1011ed081417e42f85`
  - `icons/joplin.svg`: `032a1e670d1d2725e4ced83335c02db468f80435d27877a32c012b0e1106b5b3`
  - `icons/logseq.svg`: `5888e86163ec7064fa77d4eb7825b1782ae26600888397f7fce25c7f26d6df1c`
  - `icons/trilium.svg`: `d11d41f9a32ba0e1c2a2484a19cd40fe96918cde21f74fcd86eee4345f4de22b`
  - `icons/clickup.svg`: `bc5f176ff57afa4a9cc83ec916d5c1a4cb968e6dcb7644b1c548e738734fff74`
  - `icons/evernote.svg`: `47fd3e1994735b07063a704e604970c73f075172c156b381f25a71a7520a0de4`
  - `icons/anytype.svg`: `1836c42cb83eb1939f2ed69ebe52fe0c04d7f8a2d48c8bb375a3d7023094db1a`
  - `icons/affine.svg`: `92c92b9ef8b167398764f258df5cbe9af69d49bc45585ec573279af2ee8187a1`
  - `icons/notesnook.svg`: `02db165c6008b9ebe019bafe2fe38a8ea6ed2f63b925cde3974c79f0b4bd8893`

## Destination

- `apps/website/scripts/covers/logos/obsidian.svg`
- `apps/website/scripts/covers/logos/notion.svg`
- `apps/website/scripts/covers/logos/joplin.svg`
- `apps/website/scripts/covers/logos/logseq.svg`
- `apps/website/scripts/covers/logos/trilium.svg`
- `apps/website/scripts/covers/logos/clickup.svg`
- `apps/website/scripts/covers/logos/evernote.svg`
- `apps/website/scripts/covers/logos/anytype.svg`
- `apps/website/scripts/covers/logos/affine.svg`
- `apps/website/scripts/covers/logos/notesnook.svg`

The generator reads these files at build time and outputs rasterized WebP covers under `apps/website/static/blog/`.

## Modifications

The SVG files are copied unmodified. When rendering covers, `apps/website/scripts/covers/generate.ts` adds `width`, `height`, and `fill` attributes on the root `<svg>` element:

- Obsidian: `#7C3AED` (Simple Icons listed brand color)
- Notion: `#0F0F10` (matches Noura `--ink` token; Simple Icons lists `#000000`)
- Joplin: `#1071D3` (Simple Icons listed brand color)
- Logseq: `#4EA3A3` (darkened from Simple Icons `#85C8C8` for contrast on white tiles)
- Trilium: `#16161A` (matches Noura `--primary` token; Simple Icons lists `#000000`)
- ClickUp: `#7B68EE` (Simple Icons listed brand color)
- Evernote: `#00A82D` (Simple Icons listed brand color)
- Anytype: `#FF6A7B` (Simple Icons listed brand color)
- AFFiNE: `#1E96EB` (Simple Icons listed brand color)
- Notesnook: `#008837` (brand green used on `notesnook.com`; Simple Icons lists `#000000`)

The seventh logo, `apps/website/scripts/covers/logos/noura.png`, is a copy of Noura's own `assets/brand/noura-icon-1024.png`. `scripts/generate-icons.sh` writes both.

## Craft brand mark

- Source page: https://www.craft.do/brand
- Direct asset URL: https://www.craft.do/images/craft-logo-pack/SVG/craft_logo_black.svg
- Retrieved: 2026-12-20
- SHA-256 digest: `9fb4decdf8a3d0847cdd405a9ca1b7b142b67e811b8564a4d256201804a7f1e9`
- Destination: `apps/website/scripts/covers/logos/craft.svg`
- License / terms: Proprietary trademark and brand asset of Craft Docs Limited, Inc. (Craft is not listed in Simple Icons `16.41.0`). Craft's brand page prohibits altering the file or implying affiliation or endorsement.
- Modifications: None. `craft.svg` is stored unmodified with its original `#030302` fills. At render time, `apps/website/scripts/covers/generate.ts` updates only the root `width` and `height` attributes so the `299x300` viewBox displays at `46px` inside the comparison tile without altering colors or geometry.
- Notice: Used only to identify Craft in the `noura-vs-craft` comparison blog cover.

## Additional brand marks (2026-12-20)

The following eight products are not listed in Simple Icons `16.41.0` (or use a distinct app icon mark for identification). All files were retrieved on 2026-12-20 and live under `apps/website/scripts/covers/logos/`. Each remains a trademark of its owner and is used only to identify the product in Noura's comparison blog covers.

| File | Product | Owner | Source URL | Commit / version | License / terms | SHA-256 | Modifications |
|---|---|---|---|---|---|---|---|
| `onenote.svg` | OneNote | Microsoft Corporation | https://upload.wikimedia.org/wikipedia/commons/3/34/Microsoft_OneNote_Icon_%282025_-_present%29.svg | 2025–present icon | Proprietary trademark (Microsoft) | `3b197fa5d6b0e1753f8de47f5518c95d2e9b30c32ea969554b3f61db25eab342` | None; original gradients preserved. Generator sets root `width`/`height` to `50`. |
| `apple-notes.png` | Apple Notes | Apple Inc. | https://upload.wikimedia.org/wikipedia/commons/8/8a/Apple_Notes_%28macOS%29.png | macOS app icon (`380x380`) | Proprietary trademark (Apple) | `ba1ea135f3b9054bce5dc75e8d09b35ba929f0e1c95463019f6637c8ddd1f0a9` | None; embedded as `66px` `<img>`. |
| `capacities.svg` | Capacities | Capacities GmbH | https://capacities.io/ (inline `.app-icon-mark` SVG) | Live site SVG (2026-12-20) | Proprietary trademark (Capacities) | `5836a7ed92a101d246de01e870b2cf3e7e1f63ee9d52ffc47e4e850ada2ae283` | None; generator sets `style="color:#0F0F10"` and `width`/`height` to `50`. |
| `bear.svg` | Bear | Shiny Frog Ltd. | https://bear.app/images/website-icons/icon.svg | Live site SVG (2026-12-20) | Proprietary trademark (Shiny Frog) | `879fa6f041b8e24fedcd1ab6588f3386ed34b4a27eb31d0b276c19805b1fea18` | None; original `#DD4C4F` fill preserved. Generator sets `width`/`height` to `50`. |
| `typora.png` | Typora | Typora | https://typora.io/img/icon_512x512.png | Live site icon (`512x512`) | Proprietary trademark (Typora) | `eb4d7e7212280bdbaf55318fea3afacb429c99f4644a743fc112576c8b4edf84` | None; embedded as `68px` `<img>`. |
| `appflowy.svg` | AppFlowy | AppFlowy-IO | https://raw.githubusercontent.com/AppFlowy-IO/AppFlowy/main/frontend/appflowy_flutter/assets/images/flowy_logo.svg | Commit `8fcee27d9bd93aad4ee0191d5d8d915d6a9a4e93` | AGPL-3.0 (repo license); brand mark trademark of AppFlowy-IO | `efa7e1099409e706d8048d38965cee60e8afbb3936752a72a51b6ec4247fc6d4` | None; original multi-color paths preserved. Generator sets `width`/`height` to `48`. |
| `upnote.svg` | UpNote | UpNote | https://getupnote.com/static/images/upnote_logo.svg | Live site SVG (2026-12-20) | Proprietary trademark (UpNote) | `6090f092f8e01f941af8c69dfd970816d253a23474eb50f660279dd3277c396b` | Added `viewBox="0 0 20 23"` on root `<svg>` so scaling inside the tile preserves geometry; original gradients preserved. Generator sets `width`/`height` to `50`. |
| `standard-notes.svg` | Standard Notes | Standard Notes / Proton | https://raw.githubusercontent.com/standardnotes/app/main/packages/icons/src/Icons/ic-standard-notes.svg | Commit `9cd8ddcf6aca08cca504310ad3b3aa144dc93079` | AGPL-3.0 (repo license); brand mark trademark of Standard Notes / Proton | `1cc3f9b4b1abdc4ce9d9ddd30918d731911c6d980847aa0026c65ecd3877ca6b` | None; generator overrides root `fill="none"` with `fill="#086DD6"` and sets `width`/`height` to `52`. |

## Notices

CC0 1.0 Universal carries no attribution obligation for the Simple Icons SVG files themselves. Each logo remains a trademark of its owner (Obsidian, Notion Labs, Laurent Cozic / Joplin, Logseq, Trilium / TriliumNext, ClickUp, Craft Docs Limited, Inc., Evernote, Microsoft Corporation, Apple Inc., Any Association / Anytype, Capacities GmbH, Shiny Frog Ltd., Typora, Toeverything / AFFiNE, AppFlowy-IO, UpNote, Streetwriters / Notesnook, and Standard Notes / Proton). These covers use the marks only to identify the products compared in Noura's blog posts.

## Review

Reviewed for the repository owner on 2026-12-20.
