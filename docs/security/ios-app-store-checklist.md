# iOS App Store Security, Privacy, and Provenance Checklist

Release verification checklist for `apps/ios` (`org.noura.ios`, `org.noura.ios.share`, `org.noura.ios.widgets`; the version is `MARKETING_VERSION` in `apps/ios/project.yml`) prior to TestFlight external distribution and App Store submission.

See also: [iOS Keychain and backup audit](ios-keychain-audit.md), [Threat model](threat-model.md), and [Third-Party Notices](../../THIRD_PARTY_NOTICES.md).

---

## 1. App Privacy Nutrition Details (App Store Connect)

Noura is local-first: local workspace creation, editing, search, and bundled plugins require no account and make zero network requests. Network calls occur only when the user explicitly signs into Sync v2 or configures an AI provider key.

- **Data Used to Track You:** None. Noura embeds no advertising SDKs, third-party analytics SDKs, or cross-app tracking identifiers (`IDFA` / `ASIdentifierManager` is never linked).
- **Data Linked to You (only when Sync v2 is enabled), for app functionality and never for tracking:**
  - *Email Address* and *User ID*: the sync account.
  - *Device ID*: each device's ID and public keys on the server.
  - *Other Usage Data*: storage, daily transfer, and the last month the account used sync.
  - *Other User Content* and *Photos or Videos*: workspace files, encrypted on the device before upload (`crates/sync-protocol`, `crates/sync-key-envelope`). The server can't read them, so declaring them is a cautious choice.
- **Data Not Linked to You / Diagnostics:**
  - Local diagnostic logs stay on-device unless exported by the user and never contain Keychain secrets, AI provider keys, or recovery kit secrets.
- **AI Providers (User-Configured):**
  - API requests go directly from the device to the user-selected AI provider endpoint using the user's own Keychain-stored provider key (`org.noura.ai`). The key screen names the provider above **Connect**, and nothing is sent before that (Guideline 5.1.2(i)). On iPhone and iPad a provider that searches the web itself is the only one that gets the query. With other providers, searches go to Exa, Parallel or Tavily, and the screen says so.
- **Checklist before submission:**
  - [ ] Confirm `NSPrivacyAccessedAPITypes` (`PrivacyInfo.xcprivacy`) declares any Required Reason APIs used by the app, extensions, and Rust/Apple frameworks (for example file timestamps, disk space, and `UserDefaults` in App Group).
  - [ ] Confirm the photo and file pickers in Chat need no usage string: `PhotosPicker` and the document picker run outside the app and return only what you choose.
  - [ ] Confirm App Store Connect privacy questionnaire reflects optional Sync v2 account/ciphertext data and zero tracking.

---

## 2. Sandbox Scopes: `NSFilePresenter`, Files.app & App Group

- **App Group (`group.org.noura.shared`):**
  - Entitlement `com.apple.security.application-groups` (`group.org.noura.shared`) is granted solely to `Noura` (`org.noura.ios`), `NouraShareExtension` (`org.noura.ios.share`), and `NouraWidgets` (`org.noura.ios.widgets`).
  - **Share Extension (`NouraShareExtension`):**
    - `APPLICATION_EXTENSION_API_ONLY = YES`; does not link `libmobile_ffi.a` or SQLite.
    - Writes canonical Markdown notes (`id: note_<ulid>`, `type: note`, `created`, `updated` frontmatter) and attachments atomically via `NSFileCoordinator` into `<AppGroup>/Inbox/`.
    - `NSExtensionActivationRule` uses explicit capability keys (`NSExtensionActivationSupportsText`, `NSExtensionActivationSupportsWebURLWithMaxCount`, `NSExtensionActivationSupportsWebPageWithMaxCount`, `NSExtensionActivationSupportsImageWithMaxCount`, `NSExtensionActivationSupportsFileWithMaxCount`) rather than `TRUEPREDICATE`, which App Store Review rejects.
  - **Widgets (`NouraWidgets`):**
    - `APPLICATION_EXTENSION_API_ONLY = YES`; does not link `libmobile_ffi.a` or SQLite.
    - Reads only the derived `WidgetSnapshot.json` cache from `<AppGroup>/` and opens the main app via `noura://` deep links (`noura://capture`, `noura://workspace/...`, `noura://plugins/tasks`, `noura://inbox`, `noura://search`).
- **Documents Container & Files.app:**
  - `UIFileSharingEnabled = true` and `LSSupportsOpeningDocumentsInPlace = true` expose local workspaces in *Files > On My iPhone > Noura* as ordinary Markdown files and folders.
  - **New workspace** opens the system folder window. Noura keeps a bookmark for a chosen folder outside its own (`WorkspaceFolders.swift`) and refuses iCloud Drive and other services, whose files may not be downloaded.
  - `WorkspaceFilePresenterCoordinator` registers `NSFilePresenter` instances for both the open workspace root and `<AppGroup>/Inbox/` while the app is active, unregisters them in `.background` so `filecoordinationd` never terminates a suspended app, and runs `QuickCaptureInbox.ingest` + `local-core` `reconcile()` on foregrounding and coordinated change events.
- **Checklist before submission:**
  - [ ] Verify provisioning profiles for `org.noura.ios`, `org.noura.ios.share`, and `org.noura.ios.widgets` all include the `group.org.noura.shared` App Group capability.
  - [ ] Verify Share Extension captures (text, Safari URL, image, PDF) ingest cleanly into `Inbox/` on a physical device when Noura is cold-launched and when foregrounded.
  - [ ] Verify external edits made in Files.app reconcile into `local-core` without file-coordination hangs across background/foreground transitions.

---

## 3. Data Protection Keychain Usage

Full runtime details and physical-device checks are tracked in [docs/security/ios-keychain-audit.md](ios-keychain-audit.md).

- **Sync v2 Device Secrets (`org.noura.sync.v2`):** Ed25519 signing seed, X-Wing seed, session token, and journal counters stored via `crates/local-core/src/device_keychain.rs`.
- **AI Provider Keys (`org.noura.ai`):** Stored via `crates/local-core/src/credentials.rs` (`SystemCredentials`).
- **Protection Class & Non-Syncing:** All items use `kSecAttrAccessibleWhenUnlockedThisDeviceOnly`, `SecAccessControl` (`AccessibleWhenUnlockedThisDeviceOnly`), and synchronization disabled (`kSecAttrSynchronizable = false`) so secrets never enter iCloud Keychain or device backups.
- **Checklist before submission:**
  - [ ] Complete all 8 physical-device checks in `docs/security/ios-keychain-audit.md#physical-device-checklist`.
  - [ ] Confirm no secrets appear in `Documents/`, `Application Support/`, `WidgetSnapshot.json`, or diagnostic logs.

---

## 4. E2EE Encryption & Export Compliance

- **Cryptographic Algorithms Shipped in Binary:**
  - Sync v2 client-side end-to-end encryption (`crates/sync-protocol`, `crates/sync-key-envelope`): Ed25519 signatures (`ed25519-dalek`), X25519 / X-Wing / ML-KEM key encapsulation (`x25519-dalek`, `hpke`), AEAD encryption (`chacha20poly1305`, `aead-stream`), cryptographic hashing (`blake3`), and standard OS/Rust TLS (`rustls` / `ring` / `NSURLSession`) for HTTPS/WebSocket transport.
- **Export compliance:**
  - `apps/ios/Config/Info.plist` leaves out `ITSAppUsesNonExemptEncryption`, so App Store Connect asks its encryption questions for each build. `YES` without a code from Apple can get an upload refused. Set `NO` only after Apple confirms that the app needs no documents.
  - Noura ships its own copies of published algorithms, so its encryption goes beyond what iOS provides. Apple then asks for a French declaration if the App Store offers the app in France.
  - US rules exempt an app whose encryption source is public. Otherwise License Exception ENC §740.17(b)(1) applies, with an annual self-classification report where required.
- **Checklist before submission:**
  - [ ] Answer the encryption questions for each TestFlight and App Store build.
  - [ ] Confirm that the App Store availability matches the answer about France.
  - [ ] Publish the source of the shipped version, or keep the self-classification report.

---

## 5. App Store Guideline 4.7 & WebAssembly Runtime Integrity

- **Zero JIT (`PROT_EXEC`):** `crates/plugin-host` and `crates/collab-sandbox` execute WebAssembly via Wasmtime's **Pulley** bytecode interpreter (`pulley` feature enabled on `ios`), with `signals_based_traps(false)` and `memory_guard_size(0)` (`crates/plugin-host/src/runtime.rs`). No writable/executable memory pages are allocated at runtime.
- **Bundled First-Party Plugins Only (v1):** Only signed, bundled first-party `.wasm` plugins (`calendar`, `chat`, `orbs`, `projects`, `tasks`) run on iOS in v1. The desktop app downloads some of them when you add them; on iOS they ship in the app. Plugins from a folder, from GitHub or built with AI never run on iOS. A synced workspace that uses one lists it as unavailable on the device.
- **Checklist before submission:**
  - [ ] Confirm `apps/ios/Noura/Resources/KernelPlugins/` contains only the five first-party mobile plugins (`calendar`, `chat`, `orbs`, `projects`, `tasks`) built from pinned workspace sources.
  - [ ] Confirm no UI path on iOS allows downloading or executing arbitrary third-party `.wasm` binaries, and that Chat has no tool to install a plugin.

---

## 6. Microphone & Speech Permissions (Deferred Post-v1 / Phase 5)

- **Current v1 Status:** Mobile microphone capture and on-device `Transcription` are deferred to Phase 5 (`mobile-client/spec.md` §7). `crates/speech/Cargo.toml` gates desktop audio/clipboard crates (`handy-recorder`, `arboard`, `enigo`) behind `not(any(target_os = "ios", target_os = "android"))`.
- **Info.plist Hygiene:** Because v1 does not access the microphone or Apple Speech recognition, `NSMicrophoneUsageDescription` and `NSSpeechRecognitionUsageDescription` must remain **absent** from `apps/ios/Config/Info.plist` and extension plists (declaring unused sensitive usage strings can trigger App Store Review rejections).
- **Checklist when Phase 5 lands:**
  - [ ] Add `NSMicrophoneUsageDescription` (and `NSSpeechRecognitionUsageDescription` if Apple Speech is used) with clear user-facing purpose strings.
  - [ ] Verify audio session interruption handling, background recording indicator (`UIBackgroundModes: audio` only if background recording is supported), and on-device-only processing disclosure.

---

## 7. Bundled Open-Source Notices & Provenance

- **Repository License & Audit:** Workspace is MIT-licensed; dependency licenses and security advisories are enforced with `cargo deny` (`deny.toml`).
- **Key Shipped Notices (`THIRD_PARTY_NOTICES.md`):**
  - Core Rust dependencies linked via `mobile-ffi`: `comrak` (BSD-2-Clause / MIT), `arborium` 2.18.2 + tree-sitter grammars (MIT), `hayro` 0.8.0 + Adobe CMaps / PDFium Foxit fonts (MIT / BSD-3-Clause), `security-framework` 3.7.0 (MIT/Apache-2.0), `sync-protocol` cryptographic crates (`ed25519-dalek`, `x25519-dalek`, `hpke`, `chacha20poly1305`, `blake3`), `icu_*` CLDR data (Unicode-3.0), `rusqlite` / SQLite (MIT / Public Domain), `wasmtime` / `pulley` (Apache-2.0 with LLVM exception), `yrs` (MIT, guest module inside `collab-sandbox`).
  - Adapted code provenance: `crates/editor-core` (Lockbook Unlicense / BSD-3-Clause, `docs/provenance/lockbook-editor.md`), `crates/app-core/src/ai/` prompts (OpenAI Codex Apache-2.0 `NOTICE`, `docs/provenance/codex.md`), `crates/app-core/catalog/ai-providers.json` (models.dev MIT, `docs/provenance/models-dev.md`).
- **Checklist before submission:**
  - [ ] Run `cargo deny check` across the workspace before cutting the release archive.
  - [ ] Ensure `THIRD_PARTY_NOTICES.md` (or generated license summary) is accessible from the iOS app's About / Licenses screen or bundled resources in the signed IPA.
