# Manrope

`sync-server`'s account pages, device sign-in pages, and encrypted share viewer self-host Manrope (`Manrope Variable`) so they share Noura's web typography without external font requests.

## Source

- Package: `@fontsource-variable/manrope` 5.3.0 from npm
- Source path: `files/manrope-latin-wght-normal.woff2`, `files/manrope-latin-ext-wght-normal.woff2`, and `LICENSE`
- Upstream project: https://github.com/sharanda/manrope
- License: SIL Open Font License 1.1, Copyright 2019 The Manrope Project Authors, from the package's `LICENSE`

## Destination

`crates/sync-server/assets/fonts/` holds `manrope-latin-wght-normal.woff2`, `manrope-latin-ext-wght-normal.woff2`, and the license as `OFL.txt`. `crates/sync-server/src/accounts/mod.rs` embeds both `.woff2` files and serves them under `/account/assets/`.

## Modifications

None (`copied unmodified`).

Exact SHA-256 checksums of the source and destination files:

| File | SHA-256 |
| --- | --- |
| `manrope-latin-wght-normal.woff2` | `a30ddcd349703aff7464c34bef3fffdff405ee50c113440d7c8693c02d210972` |
| `manrope-latin-ext-wght-normal.woff2` | `3911b66d9f2e005a4b989223405d0e5032619c668597ba467cc76a23c8fffcfb` |
| `OFL.txt` (`LICENSE`) | `d826ab6583b12c26807d8716a545bdbbb672df04f48608a364ba9efdbe501c30` |

## Notices

`THIRD_PARTY_NOTICES.md` and `crates/sync-server/THIRD_PARTY_NOTICES.txt` carry the full SIL Open Font License 1.1 notice, and `crates/sync-server/assets/fonts/OFL.txt` stays alongside the bundled font files.

## Review

Reviewed and verified on 2026-12-16.
