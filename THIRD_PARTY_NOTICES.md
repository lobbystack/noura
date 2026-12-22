# Third-Party Notices

noura uses third-party dependencies under their respective licenses. The lockfiles and automated license report provide the dependency inventory.

Each desktop package bundles `THIRD_PARTY_LICENSES.html`, which lists the crates the desktop app links, with their license texts. Each [GitHub release](https://github.com/lobbystack/noura/releases) attaches the same file as `third-party-licenses-<platform>.html`. [Releasing](docs/releasing.md#third-party-licenses-in-the-app) explains how the release workflow generates it.

The repository includes Apollo GraphQL's unmodified `rust-best-practices` agent skill under the MIT license. See `docs/provenance/apollo-rust-best-practices.md` for its pinned source and verification record.

The repository also includes the unmodified `shadcn-svelte` agent skill under the MIT license. See `docs/provenance/shadcn-svelte-skill.md` for its source record.

The v2 sync server (`sync-server`, `sync-store`, `sync-store-sqlite` and `sync-store-postgres`) uses axum (MIT), sqlx (MIT/Apache-2.0) with the SQLite it bundles (public domain) and its PostgreSQL driver, tokio and tracing (MIT), jiff (MIT/Unlicense), and hashlink (MIT/Apache-2.0) for its caches of verified chains. It reaches PostgreSQL over TLS through rustls (Apache-2.0/ISC/MIT) with ring (Apache-2.0 and ISC) and the Mozilla root certificates in `webpki-roots` (CDLA-Permissive-2.0). These are dependencies, not copied donor implementations. Atuin's server (MIT) served as a layout reference for running SQLite and PostgreSQL from one binary, and noura copied none of its code.

The sync server's account pages run passkey ceremonies with `webauthn-rs`, `webauthn-rs-core`, `webauthn-attestation-ca` and `base64urlsafedata` 0.5.5 from https://github.com/kanidm/webauthn-rs, under MPL-2.0, unmodified, and render askama templates (MIT/Apache-2.0); they send mail with lettre (MIT) or Resend's API. `account-web`, the WebAssembly module those pages load, holds `webauthn-rs-proto` and `base64urlsafedata` 0.5.5 under MPL-2.0, unmodified, with wasm-bindgen, js-sys and web-sys (MIT/Apache-2.0). The module ships with `crates/account-web/THIRD_PARTY_NOTICES.txt`, which names those crates and carries the MPL-2.0 text, and the server serves it beside the module at `/account/assets/THIRD_PARTY_NOTICES.txt`. The server's container image carries `crates/sync-server/THIRD_PARTY_NOTICES.txt` at `/usr/share/noura/THIRD_PARTY_NOTICES.txt`, which names the crates the binary links and carries the MPL-2.0 text. The server's tests sign up with passkey-rs (`passkey-client` and `passkey-authenticator`, MIT/Apache-2.0), and account-web's browser test drives Chrome through chromiumoxide (MIT/Apache-2.0). These are dependencies, not copied donor implementations.

The Orbs' browser tools find a page's site with the `psl` crate 2.1.279 (MIT/Apache-2.0), which compiles in Mozilla's Public Suffix List without its comments, under MPL-2.0. That list is `public_suffix_list.dat` at commit `52389f110536e0a394bb64e93ed532183506f2da` (2026-12-13) of https://github.com/publicsuffix/list. The desktop packages' `THIRD_PARTY_LICENSES.html` names the same commit and carries the MPL-2.0 text, through a cargo-about clarification in `apps/desktop/packaging/about.toml`. They encode screenshots with the `png` crate (MIT/Apache-2.0). These are dependencies, not copied donor implementations.

Sync protocol v2 (`sync-protocol` and `sync-key-envelope`) uses ed25519-dalek 3 and x25519-dalek 3 (BSD-3-Clause), hpke with x-wing and ml-kem, chacha20poly1305, aead-stream and getrandom (MIT/Apache-2.0), and blake3 (CC0-1.0/Apache-2.0). These are dependencies, not copied donor implementations. Its tests read one draft-ietf-hpke-pq vector taken from the `hpke` package and the Wycheproof sets through the `wycheproof` crate (Apache-2.0); see `docs/provenance/sync-v2-test-vectors.md`.

Notable runtime dependencies include the Apache-2.0 licensed official Rust MCP SDK (`rmcp`), dual MIT/Apache-2.0 `genai`, MIT/Apache-2.0 `keyring`, and MIT `trash`. Desktop release packaging includes the generated license file described above.

The plugins that ship in each desktop package are WebAssembly components that link `wit-bindgen` (Apache-2.0 WITH LLVM-exception, Apache-2.0 or MIT), as the license file says. Their other crates also appear in the desktop binary.

Plugin calendar grids name weekdays and months and write times in your locale with ICU4X's `icu_datetime`, `icu_calendar`, `icu_time` and `icu_locale_core` (Unicode-3.0), which compile in CLDR data under the same license. `sys-locale` (MIT/Apache-2.0) reads the locale from the operating system. These are dependencies, not copied donor implementations, and the generated license file carries their license texts.

Orbs find the times of their schedule triggers with `croner` (MIT), a dependency, not copied donor code, whose license text the generated license file carries. Their file conventions follow OpenClaw (MIT) and their scheduler follows designs from IronClaw and ZeroClaw (MIT OR Apache-2.0); noura copied none of their code. See `docs/provenance/orbs-design.md`.

Continue with ChatGPT checks the ID token OpenAI returns with `ring` (Apache-2.0 and ISC), a dependency, not copied donor code. The flow follows OpenAI's Sign in with ChatGPT documentation, and OpenCode (MIT) served as a reference; noura copied none of its code. See `docs/provenance/chatgpt-sign-in.md`.

On macOS, an Orb's commands read this computer's trusted root certificates from a file Noura writes with `rustls-native-certs` (Apache-2.0/ISC/MIT), a dependency, not copied donor code, whose license text the generated license file carries.

When the AI reads a web page, `local-core` decodes it with `encoding_rs` ((Apache-2.0 OR MIT) AND BSD-3-Clause), parses its HTML with `html5ever` and `markup5ever` (MIT/Apache-2.0), and turns it into text with `html2text` (MIT). These are dependencies, not copied donor implementations, and the generated license file carries their license texts.

## atomicwrites 0.4.4 (Windows device settings)

Windows settings persistence uses the MIT-licensed `atomicwrites` dependency from https://github.com/untitaker/rust-atomicwrites, pinned in Cargo.lock. No implementation source was copied. The distributed crate's license follows.

Copyright (c) 2015 Markus Unterwaditzer

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## yrs 0.26.0 (native text collaboration)

Dependency source and verification: [Yrs provenance](docs/provenance/yrs.md). The collaboration sandbox's tests use the crates.io package unchanged, and no shipped binary links it. The sandbox's guest module builds from a patched copy of the package in `crates/collab-sandbox-guest/vendor/yrs`; the provenance record lists each change.

The MIT License (MIT)

Copyright (c) 2020

- Bartosz Sypytkowski <b.sypytkowski@gmail.com>
- Kevin Jahns <kevin.jahns@pm.me>.

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## security-framework 3.7.0 (macOS Keychain interaction)

Native credential access uses the MIT option of the MIT/Apache-2.0 licensed `security-framework` dependency from https://github.com/kornelski/rust-security-framework. The version and checksum are pinned in Cargo.lock. No implementation source was copied.

The MIT License (MIT)

Copyright (c) 2015 Steven Fackler

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## egui default fonts

The desktop app draws text with the fonts egui bundles in `epaint_default_fonts` 0.37.0:

- **Ubuntu Light**: Copyright 2011 Canonical Ltd., under the Ubuntu Font Licence 1.0
- **Noto Emoji**: Copyright 2013 Google Inc., under the SIL Open Font License 1.1
- **Hack**: Copyright 2018 Source Foundry Authors, under the MIT License, with Bitstream Vera glyphs Copyright 2003 Bitstream, Inc., under the Bitstream Vera License
- **emoji-icon-font** and its `egui-icons` subset: Copyright 2014 John Slegers, under the MIT License

The crate's `fonts` folder holds each font's full license text. Noura uses the crate as a dependency and copies no font file from it into this repository. The interface draws in Public Sans, below, with egui's fonts behind it. On macOS and Windows the app also reads the system's own font, San Francisco or Segoe UI, at launch, for symbols such as ⌘ that Public Sans lacks, and Noura ships neither.

## Public Sans 5.3.0 (interface font)

The desktop app draws its interface and notes in Public Sans, the legacy app's font, from `@fontsource-variable/public-sans` 5.3.0. `crates/app-ui/assets/fonts` holds its Latin, Latin Extended and Vietnamese subsets, converted from WOFF2 to TTF, and the license. See [`docs/provenance/public-sans.md`](docs/provenance/public-sans.md). Every desktop package carries this license in `THIRD_PARTY_LICENSES.html`.

```text
Copyright 2015 The Public Sans Project Authors (https://github.com/uswds/public-sans) PublicSans-Italic[wght].ttf: Copyright 2015 The Public Sans Project Authors (https://github.com/uswds/public-sans)

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL


-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, embed, modify,
redistribute, and sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```

## Manrope 5.3.0 (sync-server account font)

`sync-server`'s account pages, device sign-in pages, and share viewer self-host Manrope (`Manrope Variable`) from `@fontsource-variable/manrope` 5.3.0. `crates/sync-server/assets/fonts/` holds its Latin and Latin Extended subsets (`manrope-latin-wght-normal.woff2` and `manrope-latin-ext-wght-normal.woff2`) unmodified alongside `crates/sync-server/assets/fonts/OFL.txt`. See [`docs/provenance/manrope.md`](docs/provenance/manrope.md).

```text
Copyright 2019 The Manrope Project Authors (https://github.com/sharanda/manrope)

This Font Software is licensed under the SIL Open Font License, Version 1.1.
This license is copied below, and is also available with a FAQ at:
http://scripts.sil.org/OFL


-----------------------------------------------------------
SIL OPEN FONT LICENSE Version 1.1 - 26 February 2007
-----------------------------------------------------------

PREAMBLE
The goals of the Open Font License (OFL) are to stimulate worldwide
development of collaborative font projects, to support the font creation
efforts of academic and linguistic communities, and to provide a free and
open framework in which fonts may be shared and improved in partnership
with others.

The OFL allows the licensed fonts to be used, studied, modified and
redistributed freely as long as they are not sold by themselves. The
fonts, including any derivative works, can be bundled, embedded,
redistributed and/or sold with any software provided that any reserved
names are not used by derivative works. The fonts and derivatives,
however, cannot be released under any other type of license. The
requirement for fonts to remain under this license does not apply
to any document created using the fonts or their derivatives.

DEFINITIONS
"Font Software" refers to the set of files released by the Copyright
Holder(s) under this license and clearly marked as such. This may
include source files, build scripts and documentation.

"Reserved Font Name" refers to any names specified as such after the
copyright statement(s).

"Original Version" refers to the collection of Font Software components as
distributed by the Copyright Holder(s).

"Modified Version" refers to any derivative made by adding to, deleting,
or substituting -- in part or in whole -- any of the components of the
Original Version, by changing formats or by porting the Font Software to a
new environment.

"Author" refers to any designer, engineer, programmer, technical
writer or other person who contributed to the Font Software.

PERMISSION & CONDITIONS
Permission is hereby granted, free of charge, to any person obtaining
a copy of the Font Software, to use, study, copy, merge, publish, distribute,
sublicense, and/or sell modified and unmodified copies of the Font
Software, subject to the following conditions:

1) Neither the Font Software nor any of its individual components,
in Original or Modified Versions, may be sold by itself.

2) Original or Modified Versions of the Font Software may be bundled,
redistributed and/or sold with any software, provided that each copy
contains the above copyright notice and this license. These can be
included either as stand-alone text files, human-readable headers or
in the appropriate machine-readable metadata fields within text or
binary files as long as those fields can be easily viewed by the user.

3) No Modified Version of the Font Software may use the Reserved Font
Name(s) unless explicit written permission is granted by the corresponding
Copyright Holder. This restriction only applies to the primary font name as
presented to the users.

4) The name(s) of the Copyright Holder(s) or the Author(s) of the Font
Software shall not be used to promote, endorse or advertise any
Modified Version, except to acknowledge the contribution(s) of the
Copyright Holder(s) and the Author(s) or with their explicit written
permission.

5) The Font Software, modified or unmodified, in part or in whole,
must be distributed entirely under this license, and must not be
distributed under any other license. The requirement for fonts to
remain under this license does not apply to any document created
using the Font Software.

TERMINATION
This license becomes null and void if any of the above conditions are
not met.

DISCLAIMER
THE FONT SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO ANY WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT
OF COPYRIGHT, PATENT, TRADEMARK, OR OTHER RIGHT. IN NO EVENT SHALL THE
COPYRIGHT HOLDER BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
INCLUDING ANY GENERAL, SPECIAL, INDIRECT, INCIDENTAL, OR CONSEQUENTIAL
DAMAGES, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
FROM, OUT OF THE USE OR INABILITY TO USE THE FONT SOFTWARE OR FROM
OTHER DEALINGS IN THE FONT SOFTWARE.
```

## Heroicons

The desktop app draws its interface icons from Heroicons' SVG path definitions, copied from `heroicons` 2.2.0 into `crates/app-ui/src/icons/heroicons.rs`. See [`docs/provenance/heroicons.md`](docs/provenance/heroicons.md).

```text
MIT License

Copyright (c) Tailwind Labs, Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## Octicons GitHub mark (marketing site)

The marketing site draws the GitHub logo with the `mark-github-24` path from Primer Octicons v19.33.0, copied unchanged into `apps/website/src/lib/components/Icon.svelte`. See [`docs/provenance/octicons-mark-github.md`](docs/provenance/octicons-mark-github.md).

```text
MIT License

Copyright (c) 2026 GitHub Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

## comrak 0.50.0 (Markdown parser)

The editor parses Markdown with `comrak`, a dependency pinned in Cargo.lock. Noura copies no comrak source. Its distributed `COPYING` file carries the notices below for the code the editor ships: comrak under the BSD 2-Clause License, the cmark-gfm code it derives from under the same license, and the houdini, buffer and utf8proc code it adapts under the MIT License. The CommonMark spec and test files that `COPYING` also covers stay out of the build.

Copyright (c) 2017–2025, Comrak contributors

All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

- Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

cmark-gfm, derived from https://github.com/github/cmark: Copyright (c) 2014, John MacFarlane. All rights reserved. Licensed under the BSD 2-Clause License above.

houdini (`houdini.h`, `houdini_href_e.c`, `houdini_html_e.c`, `houdini_html_u.c`), from https://github.com/vmg/houdini: Copyright (C) 2012 Vicent Martí. `buffer.h`, `buffer.c` and `chunk.h`: Copyright 2012 GitHub, Inc. `utf8.c`, from utf8proc (http://www.public-software-group.org/utf8proc): Copyright 2009 Public Software Group e. V., Berlin, Germany. Each is licensed as follows:

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## arborium 2.18.2 and its grammars (code highlighting)

The editor highlights fenced code in notes with `arborium` 2.18.2, used unmodified and pinned in Cargo.lock, under the MIT option of its `MIT OR Apache-2.0` license: Copyright (c) 2024 Amos Wenger. Noura copies none of its source. arborium links the tree-sitter runtime (`arborium-tree-sitter`, Copyright (c) 2018-2024 Max Brunsfeld) and parsers generated from these grammars, each under the MIT License:

- Bash (tree-sitter/tree-sitter-bash): Copyright (c) 2017 Max Brunsfeld
- C, C++, Go, HTML, JavaScript and JSON (tree-sitter/tree-sitter-c, -cpp, -go, -html, -javascript, -json): Copyright (c) 2014 Max Brunsfeld
- C# (tree-sitter/tree-sitter-c-sharp): Copyright (c) 2014-2023 Max Brunsfeld, Damien Guard, Amaan Qureshi, and contributors
- CSS and JSDoc (tree-sitter/tree-sitter-css, -jsdoc): Copyright (c) 2018 Max Brunsfeld
- Diff (the-mikedavis/tree-sitter-diff): Copyright (c) 2021 Michael Davis
- Java (tree-sitter/tree-sitter-java): Copyright (c) 2017 Ayman Nadeem
- Kotlin (fwcd/tree-sitter-kotlin): Copyright (c) 2019 fwcd
- Lua (tree-sitter-grammars/tree-sitter-lua): Copyright (c) 2021 Munif Tanjim
- Markdown (tree-sitter-grammars/tree-sitter-markdown): Copyright (c) 2021 Matthias Deiml
- PHP (tree-sitter/tree-sitter-php): Copyright (c) 2017 Josh Vera, GitHub, and Copyright (c) 2019 Max Brunsfeld, Amaan Qureshi, Christian Frøystad, Caleb White
- Python (tree-sitter/tree-sitter-python): Copyright (c) 2016 Max Brunsfeld
- Ruby (tree-sitter/tree-sitter-ruby): Copyright (c) 2016 Rob Rix
- Rust (grammar-orchard/tree-sitter-rust-orchard on Codeberg): Copyright (c) 2017 Maxim Sokolov
- SQL (DerekStride/tree-sitter-sql): Copyright (c) 2021 Derek Stride
- Swift (alex-pinkus/tree-sitter-swift): Copyright (c) 2021 alex-pinkus
- TOML (tree-sitter-grammars/tree-sitter-toml): Copyright (c) Ika
- TypeScript and TSX (tree-sitter/tree-sitter-typescript): Copyright (c) 2017 Max Brunsfeld
- XML (tree-sitter-grammars/tree-sitter-xml): Copyright (c) 2023 ObserverOfTime
- YAML (tree-sitter-grammars/tree-sitter-yaml): Copyright (c) 2024 tree-sitter-grammars contributors, and Copyright (c) 2019-2021 Ika

Each grammar's crate README records the upstream commit it was generated from. The MIT License for arborium, the runtime and each grammar:

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## AVIF decoding

The desktop app decodes AVIF images in notes with these crates. Noura uses them unmodified, pinned in Cargo.lock, and copies none of their source. The `THIRD_PARTY_LICENSES.html` file in each desktop package carries their full license texts.

- `avif-decode` 3.0.0, under the BSD 3-Clause License: Copyright 2021 Kornel Lesiński
- `rav1d` 1.1.0, a Rust port of the dav1d AV1 decoder, under the BSD 2-Clause License: Copyright © 2018-2019, VideoLAN and dav1d authors, and Copyright © 2023-2024, VideoLAN, dav1d authors, and Internet Security Research Group
- `yuv` 0.8.19, under the BSD 3-Clause option of its `BSD-3-Clause OR Apache-2.0` license: Copyright (c) Radzivon Bartoshyk

`avif-parse`, which reads the AVIF file around the AV1 data, uses the Mozilla Public License 2.0 and appears in the MPL-2.0 list below.

## hayro 0.8.0 (PDF rendering)

The desktop app opens, draws, searches and unlocks PDFs with Laurenz Stampfl's `hayro`, `hayro-interpret` and `hayro-syntax` 0.8.0, and the crates they bring, under the MIT option of their `Apache-2.0 OR MIT` licenses. Noura uses them unmodified, pinned in Cargo.lock, and copies none of their source. The `THIRD_PARTY_LICENSES.html` file in each desktop package carries their full license texts.

`hayro-interpret` builds in two sets of files whose licenses differ from the crate's own:

- PDFium's Foxit fonts, which stand in for the standard PDF fonts a PDF doesn't embed, under the BSD 3-Clause License. Original code copyright 2014 Foxit Software Inc.
- An ICC profile for CMYK colors from Compact-ICC-Profiles, under CC0-1.0, which asks for no notice.

`hayro-cmap` builds in Adobe's CMap resources under the BSD 3-Clause License. Both notices follow.

Copyright 1990-2023 Adobe. All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

Neither the name of Adobe nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

Copyright 2014 PDFium Authors. All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

- Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
- Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.
- Neither the name of Google Inc. nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## Speech (Handy, anarlog and handy-computer/models)

`crates/speech` records audio, runs speech-to-text models and pastes into other apps. It uses transcribe-cpp (MIT), which builds transcribe.cpp and ggml (MIT), handy-recorder (MIT), hf-hub (Apache-2.0), rubato (MIT/Apache-2.0), hound (Apache-2.0), enigo (MIT), arboard (MIT/Apache-2.0), rtrb (MIT/Apache-2.0), cidre (MIT) on macOS, wasapi (MIT) and windows (MIT/Apache-2.0) on Windows, and libpulse-binding (MIT/Apache-2.0) on Linux. The desktop app adds global-hotkey and tray-icon (MIT/Apache-2.0), objc2-user-notifications (Zlib/Apache-2.0/MIT) on macOS, and ashpd (MIT) and zbus (MIT) on Linux. The Dictation plugin matches custom words with strsim (MIT) and natural (MIT), and it and the Transcription plugin name languages with isolang (Apache-2.0). These are dependencies, and the generated license file carries their license texts.

Three donors' code came along, each recorded in `docs/provenance/`:

- [Handy](docs/provenance/handy.md): the macOS and Windows pastes that wait for the target app to read the clipboard, the model grades, and the Dictation plugin's shortcut modes, custom words and menu.
- [anarlog](docs/provenance/anarlog.md): system audio capture on macOS and Windows, the check on Windows and Linux for another app using the microphone, and the Transcription plugin's Summary prompts and length policy.
- [handy-computer/models](docs/provenance/handy-models.md): the model catalog, `crates/speech/catalog/catalog.json`.

Noura ships no speech model. You download each one from Hugging Face in Settings, under the license Settings shows; Parakeet Ultra uses CC BY 4.0.

### Handy

MIT License

Copyright (c) 2025 CJ Pais

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

### anarlog

MIT License

Copyright (c) 2023-present Fastrepl, Inc.

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

### handy-computer/models

MIT License

Copyright (c) the handy-computer/models authors (https://github.com/handy-computer/models)

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## models.dev (AI provider catalog)

`crates/app-core/catalog/ai-providers.json` lists the AI providers Settings offers. `scripts/ai-providers.sh` writes it from the models.dev catalog. [The models.dev provenance record](docs/provenance/models-dev.md) lists what the script keeps and changes.

MIT License

Copyright (c) 2025 models.dev

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Lockbook Markdown editor

The editor in `crates/editor-core` and `crates/editor-egui` adapts Lockbook's Markdown editor, which its authors dedicated to the public domain under the Unlicense. The Unlicense asks for no notice. [The Lockbook editor provenance record](docs/provenance/lockbook-editor.md) lists the files taken and the changes made.

`editor-core`'s text buffer, offsets, grapheme index and word diff adapt the text model in Lockbook's `lb-rs` crate (`libs/lb/lb-rs/src/model/text/` at commit `1cd633a`), which its manifest licenses under the BSD 3-Clause License. `lb-rs` names no copyright holder, so this notice credits the Lockbook authors:

Copyright (c) 2023–2026, the Lockbook authors (https://github.com/lockbook/lockbook)

All rights reserved.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.
2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.
3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## mxc-sdk 1.2.0 (command sandbox)

The Orb runtime in `crates/orb-runtime` runs commands in Microsoft Execution Containers through `mxc-sdk` 1.2.0 from https://github.com/microsoft/mxc, used unmodified and pinned in Cargo.toml and Cargo.lock. Noura builds it with `MXC_TELEMETRY_COMPONENT_PATH` set and empty, so a Windows build links none of the telemetry component the package bundles. No implementation source was copied. Its license follows.

MIT License

Copyright (c) Microsoft Corporation.

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## Toolchains Orbs download

Noura ships none of these programs. When an Orb's run first needs one, your device downloads it from its publisher at the address in the signed toolchain manifest, `toolchains/source.json` in this repository, and Noura mirrors none of them. Each download carries its own license files, and its license governs your use of it:

- **Chrome for Testing**, from Google's `chrome-for-testing-public` storage: Google's build of Chromium, under the Chromium license (BSD-3-Clause) and the licenses of its third-party components, which `chrome://credits` lists
- **Python** on macOS and Linux, from python-build-standalone (Astral, build scripts under MPL-2.0): CPython under the Python Software Foundation License Version 2, with the libraries it bundles, such as OpenSSL (Apache-2.0), SQLite (public domain), libffi (MIT), zlib (Zlib), bzip2 and XZ Utils, each under its own license
- **Python** on Windows, the Python Software Foundation's embeddable package: CPython under the Python Software Foundation License Version 2, with the libraries it bundles, and pip (MIT) from PyPI beside it
- **uv**, from Astral's GitHub releases: MIT OR Apache-2.0
- **Node.js**, from nodejs.org: Node.js under the MIT license, with npm (Artistic-2.0), V8 (BSD-3-Clause), OpenSSL (Apache-2.0), ICU (Unicode-3.0) and the other components its `LICENSE` file lists

The Orb runtime that downloads them unpacks archives with `zip` (MIT), `tar` and `flate2` (MIT/Apache-2.0), and checks the manifest's signature with `minisign-verify` (MIT). These are dependencies, not copied donor implementations.

## OpenAI Codex (command sandbox, AGENTS.md discovery, the skills catalog and the compaction prompt)

Noura takes four pieces from https://github.com/openai/codex under the Apache License, Version 2.0. [The Codex provenance record](docs/provenance/codex.md) lists each source path and what changed:

- `crates/orb-runtime/src/denial.rs` adapts Codex's guess of whether a sandbox refused a failed command, from commit `55a27cd7`.
- `crates/app-core/src/ai/agents_md.rs` follows Codex's rules for finding nested `AGENTS.md` files, and the skills section in `crates/app-core/src/ai/prompt.rs` uses its catalog wording, both from commit `3960d8f5`.
- `crates/app-core/src/ai/compact/prompt.md` and `summary_prefix.md` are Codex's compaction prompt and summary prefix, unmodified, from commit `3960d8f5`. Noura asks for a summary with the prompt when a run's chat no longer fits its model's context window, and starts each summary with the prefix.

Each adapted file names its source and says that Noura changed it. Codex's `NOTICE` file reads:

OpenAI Codex
Copyright 2025 OpenAI

Codex's license follows.

                                     Apache License
                               Version 2.0, January 2004
                            http://www.apache.org/licenses/

    TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

    1.  Definitions.

        "License" shall mean the terms and conditions for use, reproduction,
        and distribution as defined by Sections 1 through 9 of this document.

        "Licensor" shall mean the copyright owner or entity authorized by
        the copyright owner that is granting the License.

        "Legal Entity" shall mean the union of the acting entity and all
        other entities that control, are controlled by, or are under common
        control with that entity. For the purposes of this definition,
        "control" means (i) the power, direct or indirect, to cause the
        direction or management of such entity, whether by contract or
        otherwise, or (ii) ownership of fifty percent (50%) or more of the
        outstanding shares, or (iii) beneficial ownership of such entity.

        "You" (or "Your") shall mean an individual or Legal Entity
        exercising permissions granted by this License.

        "Source" form shall mean the preferred form for making modifications,
        including but not limited to software source code, documentation
        source, and configuration files.

        "Object" form shall mean any form resulting from mechanical
        transformation or translation of a Source form, including but
        not limited to compiled object code, generated documentation,
        and conversions to other media types.

        "Work" shall mean the work of authorship, whether in Source or
        Object form, made available under the License, as indicated by a
        copyright notice that is included in or attached to the work
        (an example is provided in the Appendix below).

        "Derivative Works" shall mean any work, whether in Source or Object
        form, that is based on (or derived from) the Work and for which the
        editorial revisions, annotations, elaborations, or other modifications
        represent, as a whole, an original work of authorship. For the purposes
        of this License, Derivative Works shall not include works that remain
        separable from, or merely link (or bind by name) to the interfaces of,
        the Work and Derivative Works thereof.

        "Contribution" shall mean any work of authorship, including
        the original version of the Work and any modifications or additions
        to that Work or Derivative Works thereof, that is intentionally
        submitted to Licensor for inclusion in the Work by the copyright owner
        or by an individual or Legal Entity authorized to submit on behalf of
        the copyright owner. For the purposes of this definition, "submitted"
        means any form of electronic, verbal, or written communication sent
        to the Licensor or its representatives, including but not limited to
        communication on electronic mailing lists, source code control systems,
        and issue tracking systems that are managed by, or on behalf of, the
        Licensor for the purpose of discussing and improving the Work, but
        excluding communication that is conspicuously marked or otherwise
        designated in writing by the copyright owner as "Not a Contribution."

        "Contributor" shall mean Licensor and any individual or Legal Entity
        on behalf of whom a Contribution has been received by Licensor and
        subsequently incorporated within the Work.

    2.  Grant of Copyright License. Subject to the terms and conditions of
        this License, each Contributor hereby grants to You a perpetual,
        worldwide, non-exclusive, no-charge, royalty-free, irrevocable
        copyright license to reproduce, prepare Derivative Works of,
        publicly display, publicly perform, sublicense, and distribute the
        Work and such Derivative Works in Source or Object form.

    3.  Grant of Patent License. Subject to the terms and conditions of
        this License, each Contributor hereby grants to You a perpetual,
        worldwide, non-exclusive, no-charge, royalty-free, irrevocable
        (except as stated in this section) patent license to make, have made,
        use, offer to sell, sell, import, and otherwise transfer the Work,
        where such license applies only to those patent claims licensable
        by such Contributor that are necessarily infringed by their
        Contribution(s) alone or by combination of their Contribution(s)
        with the Work to which such Contribution(s) was submitted. If You
        institute patent litigation against any entity (including a
        cross-claim or counterclaim in a lawsuit) alleging that the Work
        or a Contribution incorporated within the Work constitutes direct
        or contributory patent infringement, then any patent licenses
        granted to You under this License for that Work shall terminate
        as of the date such litigation is filed.

    4.  Redistribution. You may reproduce and distribute copies of the
        Work or Derivative Works thereof in any medium, with or without
        modifications, and in Source or Object form, provided that You
        meet the following conditions:

        (a) You must give any other recipients of the Work or
        Derivative Works a copy of this License; and

        (b) You must cause any modified files to carry prominent notices
        stating that You changed the files; and

        (c) You must retain, in the Source form of any Derivative Works
        that You distribute, all copyright, patent, trademark, and
        attribution notices from the Source form of the Work,
        excluding those notices that do not pertain to any part of
        the Derivative Works; and

        (d) If the Work includes a "NOTICE" text file as part of its
        distribution, then any Derivative Works that You distribute must
        include a readable copy of the attribution notices contained
        within such NOTICE file, excluding those notices that do not
        pertain to any part of the Derivative Works, in at least one
        of the following places: within a NOTICE text file distributed
        as part of the Derivative Works; within the Source form or
        documentation, if provided along with the Derivative Works; or,
        within a display generated by the Derivative Works, if and
        wherever such third-party notices normally appear. The contents
        of the NOTICE file are for informational purposes only and
        do not modify the License. You may add Your own attribution
        notices within Derivative Works that You distribute, alongside
        or as an addendum to the NOTICE text from the Work, provided
        that such additional attribution notices cannot be construed
        as modifying the License.

        You may add Your own copyright statement to Your modifications and
        may provide additional or different license terms and conditions
        for use, reproduction, or distribution of Your modifications, or
        for any such Derivative Works as a whole, provided Your use,
        reproduction, and distribution of the Work otherwise complies with
        the conditions stated in this License.

    5.  Submission of Contributions. Unless You explicitly state otherwise,
        any Contribution intentionally submitted for inclusion in the Work
        by You to the Licensor shall be under the terms and conditions of
        this License, without any additional terms or conditions.
        Notwithstanding the above, nothing herein shall supersede or modify
        the terms of any separate license agreement you may have executed
        with Licensor regarding such Contributions.

    6.  Trademarks. This License does not grant permission to use the trade
        names, trademarks, service marks, or product names of the Licensor,
        except as required for reasonable and customary use in describing the
        origin of the Work and reproducing the content of the NOTICE file.

    7.  Disclaimer of Warranty. Unless required by applicable law or
        agreed to in writing, Licensor provides the Work (and each
        Contributor provides its Contributions) on an "AS IS" BASIS,
        WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or
        implied, including, without limitation, any warranties or conditions
        of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A
        PARTICULAR PURPOSE. You are solely responsible for determining the
        appropriateness of using or redistributing the Work and assume any
        risks associated with Your exercise of permissions under this License.

    8.  Limitation of Liability. In no event and under no legal theory,
        whether in tort (including negligence), contract, or otherwise,
        unless required by applicable law (such as deliberate and grossly
        negligent acts) or agreed to in writing, shall any Contributor be
        liable to You for damages, including any direct, indirect, special,
        incidental, or consequential damages of any character arising as a
        result of this License or out of the use or inability to use the
        Work (including but not limited to damages for loss of goodwill,
        work stoppage, computer failure or malfunction, or any and all
        other commercial damages or losses), even if such Contributor
        has been advised of the possibility of such damages.

    9.  Accepting Warranty or Additional Liability. While redistributing
        the Work or Derivative Works thereof, You may choose to offer,
        and charge a fee for, acceptance of support, warranty, indemnity,
        or other liability obligations and/or rights consistent with this
        License. However, in accepting such obligations, You may act only
        on Your own behalf and on Your sole responsibility, not on behalf
        of any other Contributor, and only if You agree to indemnify,
        defend, and hold each Contributor harmless for any liability
        incurred by, or claims asserted against, such Contributor by reason
        of your accepting any such warranty or additional liability.

    END OF TERMS AND CONDITIONS

    APPENDIX: How to apply the Apache License to your work.

          To apply the Apache License to your work, attach the following
          boilerplate notice, with the fields enclosed by brackets "[]"
          replaced with your own identifying information. (Don't include
          the brackets!)  The text should be enclosed in the appropriate
          comment syntax for the file format. We also recommend that a
          file or class name and description of purpose be included on the
          same "printed page" as the copyright notice for easier
          identification within third-party archives.

    Copyright 2025 OpenAI

    Licensed under the Apache License, Version 2.0 (the "License");
    you may not use this file except in compliance with the License.
    You may obtain a copy of the License at

           http://www.apache.org/licenses/LICENSE-2.0

    Unless required by applicable law or agreed to in writing, software
    distributed under the License is distributed on an "AS IS" BASIS,
    WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
    See the License for the specific language governing permissions and
    limitations under the License.

## Vercel agent-browser (the Windows Chrome spawner and snapshot references)

`crates/orb-runtime/src/browser/windows.rs` adapts `cli/src/native/cdp/windows_process.rs`, and `crates/orb-runtime/src/browser/snapshot.rs` adapts parts of `cli/src/native/snapshot.rs` and `cli/src/native/element.rs`, from https://github.com/vercel-labs/agent-browser at commit `8e9f220d` under the Apache License, Version 2.0. Each file names its source and says that Noura changed it, and [the agent-browser provenance record](docs/provenance/agent-browser.md) lists the changes. agent-browser has no `NOTICE` file. Its license, the Apache License 2.0 printed in full under OpenAI Codex above, carries this copyright line:

Copyright 2025 Vercel Inc.

## OpenCode (how a chat shows a run)

`crates/app-core/src/ai/flow.rs` and `thinking.rs`, and the files in `crates/app-ui/src/plugin_view/conversation/`, adapt rules, timings and formulas from the desktop client in https://github.com/anomalyco/opencode at commit `ead10db6` under the MIT License. [The OpenCode provenance record](docs/provenance/opencode.md) lists each source path and what changed.

MIT License

Copyright (c) 2026 Anomaly

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## componentize-qjs (optional plugin compiler toolchain)

Noura downloads prebuilt `componentize-qjs` v0.6.2 binaries on demand from https://github.com/andreiltd/componentize-qjs/releases/tag/v0.6.2 under the Apache License, Version 2.0 (printed in full under OpenAI Codex above). No source from `componentize-qjs` is copied into this repository or linked into Noura binaries. The repository has no `NOTICE` file and its root `LICENSE` file contains the unfilled Apache License 2.0 appendix template. See [the componentize-qjs provenance record](docs/provenance/componentize-qjs.md).

## BSL-1.0 crates (Windows clipboard)

eframe reaches the Windows clipboard through arboard, which uses `clipboard-win` 5.4.1 and `error-code` 3.4.0 by Douman (https://github.com/DoumanAsh). Noura uses both unmodified, pinned in Cargo.lock. Both use the Boost Software License 1.0:

Boost Software License - Version 1.0 - August 17th, 2003

Permission is hereby granted, free of charge, to any person or organization obtaining a copy of the software and accompanying documentation covered by this license (the "Software") to use, reproduce, display, distribute, execute, and transmit the Software, and to prepare derivative works of the Software, and to permit third-parties to whom the Software is furnished to do so, all subject to the following:

The copyright notices in the Software and this entire statement, including the above license grant, this restriction and the following disclaimer, must be included in all copies of the Software, in whole or in part, and all derivative works of the Software, unless such copies or derivative works are solely in the form of machine-executable object code generated by a source language processor.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, TITLE AND NON-INFRINGEMENT. IN NO EVENT SHALL THE COPYRIGHT HOLDERS OR ANYONE DISTRIBUTING THE SOFTWARE BE LIABLE FOR ANY DAMAGES OR OTHER LIABILITY, WHETHER IN CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

## 0BSD crates (single-instance handling)

A second launch of the desktop app finds the running copy through `interprocess` 2.4.6, used under the 0BSD option of its `0BSD OR Apache-2.0` license. interprocess depends on `doctest-file` 1.1.1 and, on Windows, `recvmsg` 1.0.0, both under the BSD Zero Clause License. Noura uses all three unmodified, pinned in Cargo.lock, and copies none of their source. The BSD Zero Clause License asks for no notice.

## MPL-2.0 crates

These Rust dependencies use the Mozilla Public License 2.0. Noura uses them unmodified, and crates.io serves their source at the versions pinned in Cargo.lock:

- `webauthn-rs`, `webauthn-rs-core`, `webauthn-rs-proto`, `webauthn-attestation-ca` and `base64urlsafedata` 0.5.5, which give `sync-server` its passkey support
- `option-ext` 0.2.0, which `local-core` gets through `directories` and `dirs-sys`
- `nucleo-matcher` 0.3.1, which ranks the desktop app's command palette and quick open in `app-core`
- `avif-parse` 2.1.0, which reads AVIF images in notes for `app-ui`

## Marketing website source record

- Source: a local predecessor workspace's `apps/website` (not a public repository)
- Repository URL: unavailable; the local predecessor snapshot has no Git metadata
- Exact revision: content-addressed local snapshot (no commit was available)
- Source hashes:
  - `src/routes/+page.svelte`: `a6f6365a332b21c1df383851113bf4d78560d0652d0702e29e39cf3cb0ec12b2`
  - `src/lib/components/ShaderBackground.svelte`: `c576bbce69daafa62ed4bccf1fe535d441220192cc8eb9d4f1d1f34cd1f83e28`
- Source paths: `apps/website/`
- License: MIT, as declared by the predecessor workspace
- Destination: `apps/website/`
- Modifications: integrated into the Bun workspace; rewrote product, storage, privacy, platform, and AI claims for the current noura architecture; retained the layout, responsive styling, and WebGL shader treatment
- Notice obligation: retain the predecessor MIT notice below
- Review: source and license inspected by the migration assistant; migration requested by Raphael on 2026-09-11
- Migration date: 2026-09-11

The copied source came from a local predecessor of noura, not directly from an external donor repository. The predecessor directory does not contain `.git`, so a commit identifier cannot be recovered. The hashes above pin the exact material reviewed for this migration.

### Predecessor license notice

MIT License

Copyright (c) 2018 Johannes Millan

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
