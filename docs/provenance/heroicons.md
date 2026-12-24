# Heroicons

Noura's desktop app uses Heroicons for its interface icons.

## Source

- Package: `heroicons@2.2.0` from npm
- Integrity: `sha512-yOwvztmNiBWqR946t+JdgZmyzEmnRMC2nxvHFC90bF1SUttwB6yJKYeme1JeEcBfobdOs827nCyiWBS2z/brog==`
- Source paths: `24/outline/*.svg`, `24/solid/*.svg`, and `LICENSE`
- Upstream project: https://github.com/tailwindlabs/heroicons
- License: MIT, Copyright (c) Tailwind Labs, Inc.

## Destination

`crates/app-ui/src/icons/heroicons.rs` stores 54 Heroicons on a 24-unit grid with both outline and solid `<path>` elements: `document-duplicate`, `clipboard-document-check`, `calendar`, `view-columns`, `magnifying-glass`, `share`, `cog-6-tooth`, `folder`, `folder-open`, `document-text`, `document`, `photo`, `chevron-right`, `chevron-down`, `chevron-left`, `pencil-square`, `folder-plus`, `chevron-up-down`, `check-circle`, `plus`, `x-mark`, `swatch`, `command-line`, `user-circle`, `puzzle-piece`, `link`, `arrow-path`, `information-circle`, `sun`, `moon`, `computer-desktop`, `device-phone-mobile`, `globe-alt`, `arrow-up-right`, `check`, `exclamation-triangle`, `paper-airplane`, `ellipsis-horizontal`, `trash`, `stop`, `arrow-left`, `x-circle`, `key`, `arrow-down-tray`, `language`, `signal`, `chat-bubble-left`, `microphone`, `book-open`, `calculator`, `chart-bar`, `clock`, `heart`, and `star`. It also defines a geometric circle ring (`CIRCLE`) and custom specular orb (`ORB`) symbol.

## Modifications

A script extracted each icon's `<path>` elements from `24/outline/*.svg` and `24/solid/*.svg` into Rust constants, keeping `fill-rule="evenodd"` and `clip-rule="evenodd"` on solid paths and dropping redundant per-path `stroke-linecap` and `stroke-linejoin` attributes on outline paths. `crates/app-ui/src/icons/mod.rs` wraps each icon in a `24×24` SVG and renders it white on a transparent texture with `resvg` for runtime tinting: inactive icons use `glyph.outline` with `stroke-width="1.65"`, active non-orb icons use `glyph.solid` filled white with no stroke, and the active orb renders solid white. On 2026-12-20, `device-phone-mobile` and `globe-alt` were added from the same `heroicons@2.2.0` package.

## Notices

`THIRD_PARTY_NOTICES.md` and `apps/desktop/packaging/about.hbs` carry the full MIT license from `heroicons@2.2.0`'s `LICENSE`.

## Review

Reviewed for the repository owner on 2026-12-18, and again on 2026-12-23 for the last six icons.
