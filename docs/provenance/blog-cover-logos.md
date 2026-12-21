# Simple Icons brand marks for blog covers

The blog cover generator renders comparison thumbnails with monochrome SVG marks for Obsidian, Notion, Joplin, Logseq, Trilium, and ClickUp from Simple Icons.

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

## Destination

- `apps/website/scripts/covers/logos/obsidian.svg`
- `apps/website/scripts/covers/logos/notion.svg`
- `apps/website/scripts/covers/logos/joplin.svg`
- `apps/website/scripts/covers/logos/logseq.svg`
- `apps/website/scripts/covers/logos/trilium.svg`
- `apps/website/scripts/covers/logos/clickup.svg`

The generator reads these files at build time and outputs rasterized WebP covers under `apps/website/static/blog/`.

## Modifications

The SVG files are copied unmodified. When rendering covers, `apps/website/scripts/covers/generate.ts` adds `width`, `height`, and `fill` attributes on the root `<svg>` element:

- Obsidian: `#7C3AED` (Simple Icons listed brand color)
- Notion: `#0F0F10` (matches Noura `--ink` token; Simple Icons lists `#000000`)
- Joplin: `#1071D3` (Simple Icons listed brand color)
- Logseq: `#4EA3A3` (darkened from Simple Icons `#85C8C8` for contrast on white tiles)
- Trilium: `#16161A` (matches Noura `--primary` token; Simple Icons lists `#000000`)
- ClickUp: `#7B68EE` (Simple Icons listed brand color)

The seventh logo, `apps/website/scripts/covers/logos/noura.png`, is a copy of Noura's own `assets/brand/noura-icon-1024.png`.

## Craft brand mark

- Source page: https://www.craft.do/brand
- Direct asset URL: https://www.craft.do/images/craft-logo-pack/SVG/craft_logo_black.svg
- Retrieved: 2026-12-20
- SHA-256 digest: `9fb4decdf8a3d0847cdd405a9ca1b7b142b67e811b8564a4d256201804a7f1e9`
- Destination: `apps/website/scripts/covers/logos/craft.svg`
- License / terms: Proprietary trademark and brand asset of Craft Docs Limited, Inc. (Craft is not listed in Simple Icons `16.41.0`). Craft's brand page prohibits altering the file or implying affiliation or endorsement.
- Modifications: None. `craft.svg` is stored unmodified with its original `#030302` fills. At render time, `apps/website/scripts/covers/generate.ts` updates only the root `width` and `height` attributes so the `299x300` viewBox displays at `46px` inside the comparison tile without altering colors or geometry.
- Notice: Used only to identify Craft in the `noura-vs-craft` comparison blog cover.

## Notices

CC0 1.0 Universal carries no attribution obligation for the Simple Icons SVG files themselves. Each logo remains a trademark of its owner (Obsidian, Notion Labs, Laurent Cozic / Joplin, Logseq, Trilium / TriliumNext, ClickUp, and Craft Docs Limited, Inc.). These covers use the marks only to identify the products compared in Noura's blog posts.

## Review

Reviewed for the repository owner on 2026-12-20.
