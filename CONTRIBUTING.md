# Contributing to Noura

This guide explains how to report a bug, propose a change, and pass review. Noura is local-first, so reviewers check data safety before features.

## Before you start

Workspace files are the durable product. Read [AGENTS.md](AGENTS.md) for the invariants reviewers enforce. In short: files are canonical, the local index is disposable, a path is not an identity, and managed sync stays end-to-end encrypted.

Set up the toolchain with the steps in the [README](README.md).

## Report a bug

Open a GitHub issue that includes a minimal reproduction, the expected result, the actual result, and your platform and version. Use synthetic content. Never attach real workspace files, tokens, or personal data.

Report security vulnerabilities through [SECURITY.md](SECURITY.md). Don’t open a public issue for them.

## Propose a change

Branch from `main` and give the branch a neutral name, such as `feature/workspace-reconciliation` or `fix/sync-startup-retry`. Keep each pull request focused on one problem.

Add tests with your change. Storage, format, and sync changes need coverage for malformed input, round trips, external edits, stale indexes, interrupted writes, moves, duplicate IDs, path traversal, and rebuilds.

Run the checks CI runs before you open a pull request:

```sh
scripts/check-before-push.sh
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked
scripts/check-editor-deps.sh
```

`scripts/check-before-push.sh` builds nothing and takes a few minutes at most. It scans your commits for secrets, then checks the format, every `Cargo.lock`, the dependencies' licenses and advisories, the plugin interface reference and the TypeScript kit's packages. It compares your branch with `origin/main`, so fetch first. To repeat one check, name it, as in `scripts/check-before-push.sh locks`.

The secret scan reads each commit, so a later commit that removes a key doesn't help. Take the key out of the commit that added it.

If you change the website, also run `bun run check:website` and `bun run build:website`.

Describe what changed and why in the pull request. Link the issue when one exists.

## Run tests while you edit

Each crate's integration tests build into one test binary named `it`. The file `tests/it/main.rs` declares one module per former test file, so a module path such as `sync_restore::` selects the tests that file holds:

```sh
cargo test -p app-core --test it sync_restore::
cargo test -p app-core --test it sync_restore::many_devices -- --nocapture
```

A filter matches any part of a test's name, so `sync::` also selects `workspace_sync::`. Add `-- --skip workspace_sync::` or use `--exact` when a module's name ends another's.

Three app-core tests keep binaries of their own: `sync_scale`, `sync_soak` and `sync_attachment_memory`. Each one installs a counting global allocator to measure the process's peak memory, and a process holds one global allocator. collab-sandbox's `fuzz` and `limits` keep theirs for the same reason.

Tests in one binary share a process, so a test must not change process-wide state such as environment variables, the current directory or the global tracing subscriber. To read the logs, open a capture with `support::logs::Capture` in app-core's tests. To set environment variables, run the test's work in a copy of the test binary, as `local-core`'s `remote_image_proxy` does.

When a test waits for something and gives up after a deadline, wrap the deadline in `app_core::patience`. It multiplies the deadline by `NOURA_TEST_PATIENCE`, which CI sets to 3 on Windows runners because they run the same tests three to six times slower than Linux runners. Leave a limit the test checks as it is, such as how soon a pull returns after a commit: scaling that limit would hide the slowness the test exists to catch.

Keep the loop short:

- Run the tests near your change, by module or by name, and leave the full suite to CI
- Keep incremental compilation on, which Cargo does by default; don't set `CARGO_INCREMENTAL=0`
- Give each worktree its own `target` folder. Two worktrees that share one overwrite each other's builds of the workspace crates, and each rebuilds every time
- When `target` grows past what your disk holds, run `cargo clean -p <crate>` for the crates you build most, or `cargo clean` now and then

[cargo-nextest](https://nexte.st) runs each test in a process of its own and reads its settings from `.config/nextest.toml`:

```sh
cargo nextest run -p app-core -E 'test(sync_restore::)'
cargo nextest run --profile ci --workspace
```

The `ci` profile keeps going after a failure and starts the slowest tests first. It retries no test, so a test that fails now and then fails CI until someone fixes its cause.

## Look at a screen without running the app

The app-ui tests build their windows from scenes, named app states in `crates/app-ui/tests/it/support/scenes.rs` such as `tasks-page` and `website-note`. To list them:

```sh
cargo test -p app-ui --test it scenes::list -- --ignored --nocapture
```

`scenes::snap` draws the scene you name in a 1200 by 780 window and writes what it shows:

```sh
NOURA_SCENE=tasks-page NOURA_SNAP=/tmp/tasks.png NOURA_TREE=/tmp/tasks.txt \
  cargo test -p app-ui --test it scenes::snap -- --ignored
```

- `NOURA_SNAP` names the PNG file for the window's picture, at 2 pixels per point unless you set `NOURA_RENDER_SCALE`. Drawing the picture needs a GPU or a software Vulkan driver
- `NOURA_TREE` names the text file for the window's AccessKit tree, one node a line: its role, its label in quotes, `=` and its value, and its state in brackets, as in `ListBoxOption "Today" [selected]`. Set only `NOURA_TREE` to skip the picture and the GPU
- `NOURA_THEME=dark` draws the scene in dark mode

Scenes with plugins need them built, so run `crates/plugin-sdk/build-plugins.sh` first. In a test, `support::tree(&harness)` returns the same text, and a `wait_until` that times out prints it. Add a scene to `SCENES` when a test or a render starts from that state.

## Know where CI runs your tests

CI tests each change once, in its pull request, and spreads the tests over several runners. The jobs that run your tests:

- **`tests (<platform>) / build`**: builds the workspace and its tests once per platform, then runs the doctests and the TypeScript author kit's tests. It optimizes the crypto crates and SQLite, as `.github/cargo-ci.toml` lists
- **`tests (<platform>) / test (<m>/<n>)`**: runs that build's tests in shards, four on Linux and six on Windows, each with `cargo nextest run --partition slice:<m>/<n>`. `.github/workflows/rust-tests.yml` holds both jobs
- **`tests (macos-latest) / lint, build and test`**: runs Clippy, the build, every test and the doctests in one job, since each macOS job waits for a macOS runner of its own, and those have run short since November 2026
- **`lint`**: runs `cargo fmt` and Clippy on Linux, and Clippy on Windows when `rust` changes
- **`extras`**: runs the plugin host and the collaboration sandbox on Pulley, the editor's large note in release mode, and (outside pull requests) the macOS frame-time reports. On macOS it also builds, installs and launches the packages when `packages` changes, which the `packages` job checks on Linux and Windows
- **`CI passed`**: fails when any job failed and counts a skipped job as passing, so branch protection requires only this check

Linux runs every crate's tests. macOS and Windows skip the crates in `LINUX_ONLY_TESTS` at the top of `rust-tests.yml`: `workspace-format`, `sync-protocol`, `sync-key-envelope`, `sync-store`, `account-web`, `plugin-sdk`, the plugins in `crates/plugins` and plugin-host's test plugins. A crate joins that list only when both hold:

- Its code has no platform-specific branch. `rg 'cfg!?\((not\()?(target_os|windows|unix|target_family)' crates/<crate>` finds none
- Its tests read only checked-in fixtures, and touch no temporary file, path, process, socket or credential

A new crate runs on every platform until you add it to the list.

`.github/scripts/ci-changes.sh` scopes jobs across four paths — `rust`, `server`, `packages`, and `website` — plus `warm` and `macos`:

- **`rust`**: desktop and shared Rust checks (skips `apps/website/`, root Markdown, `docs/` outside `docs/workspace-format/` and `docs/plugins/`, `.agents/`, `.claude/`, `.opencode/`, website config files, and server-only paths such as `crates/sync-server/`, `crates/account-web/`, `.dokploy/docker-compose.sync-v2.yml`, `.dokploy/docker-compose.noura-app.yml`, `scripts/check-server-image.sh`, and `scripts/build-account-web.sh`).
- **`server`**: runs `lint` (on Linux), server/store/protocol checks, and `server-image` when `crates/sync-server/`, `crates/account-web/`, `crates/sync-store*`, `crates/sync-protocol/`, `crates/sync-key-envelope/`, `.dokploy/docker-compose.sync-v2.yml`, `Dockerfile*`, `scripts/check-server-image.sh`, `scripts/build-account-web.sh`, `scripts/sqlx-prepare.sh`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `deny.toml`, `.github/`, or `THIRD_PARTY_NOTICES.md` change.
- **`packages`**: runs desktop packaging (`packages` and macOS packaging in `extras`) only when `apps/desktop/`, `crates/app-ui/`, `crates/app-core/src/`, `crates/local-core/src/`, `crates/editor-*`, `crates/plugin-*`, `crates/plugins/`, `crates/speech/`, `crates/orb-runtime/`, `crates/collab-sandbox/`, `assets/`, `scripts/package-desktop.sh`, `scripts/check-desktop-packages.sh`, `scripts/check-macos-target.py`, `scripts/macos-imports.txt`, `scripts/check-appimage-zsync.sh`, `scripts/build-shipped-plugins.sh`, `scripts/plugin-files.py`, the Linux package and repository scripts, or shared workspace/CI files change, so test-only and server-only pull requests skip installer builds.
- **`website`**: runs when `apps/website/`, `package.json`, `bun.lock`, `prettier.config.js`, `.prettierignore`, or `.github/` change.
- **`.dokploy/docker-compose.noura-app.yml`**: excluded from all four scopes so production image digest bumps run only `changes`, `secret-scan`, and `CI passed`.

On a pull request, all four scopes run when the pull request's base hasn't passed CI. After a squash merge, CI on `main` skips `rust`, `packages`, and `website` when a pull request's run already passed on the same tree, as it does when `main` hasn't moved since that run. It sets `warm` only when `rust` files changed (to refill caches) and `server` only when server files changed (so non-server merges skip rebuilding `server-image`). If `main` has moved, CI on `main` runs every job. To run every job on any branch, start the workflow from the **Actions** tab.

`macos` is false, and CI on `main` skips the macOS jobs, when they passed in a pull request's run on the same tree. `.github/scripts/ci-mac-evidence.sh` looks for that run. It accepts only runs from a branch of this repository, never from a fork, and only when both macOS jobs succeeded. If it finds none or GitHub's API fails, the macOS jobs run as before. Pull requests and manual runs never skip them for this reason.

Only runs on `main` save the build caches, so skipped macOS jobs don't refill theirs. Without a cache, a pull request's macOS tests job takes about 12 to 17 minutes longer. To refill both macOS caches, and to get the macOS frame-time reports, run every job on `main`:

```sh
gh workflow run ci.yml --ref main
```

## Share a build cache across worktrees

Dev and test builds keep only line tables for debug info, so each `target` folder stays smaller. If you build in several worktrees, install [sccache](https://github.com/mozilla/sccache) and add these lines to your shell profile so your worktrees share one cache capped at 30 GB:

```sh
export RUSTC_WRAPPER=sccache
export SCCACHE_CACHE_SIZE=30G
```

sccache reads the size when its server starts, so run `sccache --stop-server` after you change it. `sccache --show-stats` reports the cap as the max cache size. Without sccache, leave `RUSTC_WRAPPER` unset and Cargo builds as usual.

## Follow the architecture boundaries

Keep each responsibility where reviewers expect it:

- Put business rules in `crates/app-core`, `crates/local-core`, or a plugin. Keep them out of `crates/app-ui`, which draws screens and calls only `app-core`.
- Define plugin interfaces in the WIT under `crates/plugin-sdk/wit`. Plugins reach the workspace only through those interfaces, with the capabilities they were granted.
- Build a new feature as a plugin. [Kernel or plugin](docs/architecture/plugin-runtime.md#kernel-or-plugin) lists what only the kernel can do, and how a kernel engine serves plugins.
- Follow the format in `docs/workspace-format/`. `crates/workspace-format` owns parsing, validation, and deterministic serialization.

## Respect licensing and provenance

Noura ships under the MIT license. Check the license of any source you copy or adapt, and prefer mature permissively licensed code over a new implementation. Record the repository URL, exact commit, source path, license, destination, modifications, and reviewer under `docs/provenance/` before the code enters your branch. Update `THIRD_PARTY_NOTICES.md` for shipped notices. A dependency entry does not authorize copying its source.

## Write commit messages

Use a short, imperative subject that names the change. Keep the history neutral and professional.
