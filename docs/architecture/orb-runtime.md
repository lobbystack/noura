# Orb runtime architecture

`crates/orb-runtime` runs an Orb's commands, one process at a time, in an operating system sandbox, or without one when the Orb has Full access (ADR 0011). It also runs each Orb's browser. This page describes the crate's interface, the folders each run gets, the staged copy of the workspace that commands work in and how their changes reach your files, the policy a sandboxed command runs under, the egress proxy in `local-core` that commands and the browser reach the network through, the toolchains, the browser controller, and how the runtime decides whether this computer can sandbox commands at all. The crate depends on no UI crate and not on `app-core`; the `noura__run` tool in `app-core` calls it (ticket 23).

```text
crates/app-core       noura__run: approvals, labels, output for the model
   │
crates/orb-runtime    Sandbox trait, run folders, policy, probe()
   │
mxc-sdk               Seatbelt (macOS), bubblewrap (Linux), ProcessContainer (Windows)
```

## The Sandbox trait

A `Sandbox` runs one run's commands. Its calls follow the process calls of Codex's `exec-server`:

- **`start`**: takes `argv`, a working folder, extra environment variables, and whether standard input is piped. It returns a `ProcessId` at once. `argv[0]` is a path, or a name the runtime finds on the command's `PATH`.
- **`read`**: returns the output after a sequence number, in whole chunks, up to a byte cap, and at least one chunk when any is left. It waits up to a given time when nothing is new. Once the process ends and the read reaches the end of its output, the response carries the `Exit`.
- **`write`** and **`close_stdin`**: feed the process's standard input.
- **`terminate`**: ends the process and everything it started, and returns once they're gone.
- **`forget`**: drops an ended process's output.
- **`programs`**: lists the program each start resolved to.

Each chunk of output gets the next sequence number, across standard output and standard error, starting at 1. A chunk holds at most 64 KiB. The runtime keeps the newest 1 MiB of each process's output and drops older chunks first. A reader that asks for dropped output gets a `Dropped` marker first, with the count of bytes dropped so far.

An `Exit` carries the exit code, the signal on Unix, whether the time limit or `terminate` ended the process, and `sandbox_denied`. `sandbox_denied` is Codex's guess: a sandboxed command that failed and printed "operation not permitted", "permission denied" or a similar phrase, or that seccomp killed. Exit codes 2, 126 and 127 never count.

Three implementations exist:

- **`orb_runtime::sandboxed(policy)`**: runs each command in `mxc-sdk`'s sandbox
- **`orb_runtime::full_access(policy)`**: runs each command as you, with the same folders, environment and limits, and no sandbox or proxy
- **`orb_runtime::fake::FakeSandbox`**: runs nothing and returns scripted output, for tests of the code that calls a sandbox

## Run folders

`RunFolders::create(app_data, run_id)` creates each run's folders in Noura's app data folder:

```text
<app data>/runs/<run-id>/
    scratch/            $NOURA_SCRATCH and the working folder
        .home/          $HOME, and %USERPROFILE% on Windows
        .tmp/           $TMPDIR, and %TEMP% and %TMP% on Windows
    workspace/          $NOURA_WORKSPACE, the staged workspace
    stage.json          the stage's record
    stage.<n>.log       changes to the record since stage.json
    writing-back        present while a write-back runs
```

A run ID holds 1 to 64 ASCII letters, digits, `-` or `_`, so it can't name a folder outside `runs/`. A sandboxed command can write the scratch folder and the parts of the stage the Orb's `writes` reach, and nothing else. Both belong to the device, not the workspace; a run that moves takes the scratch folder along as an archive (ADR 0013).

## Run archives

The scratch folder belongs to the device, and a run that moves carries it as run blobs (`docs/workspace-format/sync-v2.md` §35, ADR 0013). `orb_runtime::archive` packs and unpacks them:

- **Base.** A base is a tar archive of the scratch folder compressed with zstd, plus an `index.json` holding each entry's path, kind, size, modification time (Unix seconds) and BLAKE3 hash. Paths start with `scratch/` or `undo/`. It is written between steps, between tool calls or while the run waits on the model, never during a step. A new base is due after 20 MiB of changed bytes (`changed_bytes` compares against the previous index) or 10 minutes, counted by `BaseSchedule`; a fake clock drives it in tests.
- **Rebuildable folders.** `node_modules`, `.venv`, `target` and the default build caches (`__pycache__`, `.pytest_cache`, `.cache`, `.npm`, `.yarn`, `.pnpm-store`, `.turbo`, `.next`, `.gradle`) stay out of archives, along with any folder the run declares. `detect_rebuildable` finds them and records each one's relative path, nearest lockfile (`package-lock.json`, `uv.lock`, `requirements.txt`, `Cargo.lock` or the declared name) and rebuild command: `npm ci`, `uv sync`, `pip install -r requirements.txt`, `cargo build --locked` or the declared command. The destination recreates those folders with those commands after unpacking; build caches list an empty command and aren't restored.
- **Delta.** A delta archive carries only files added or changed since a base's index, plus the `scratch/...` and `undo/...` deleted paths. `pack_delta` compares content hashes and link targets; `unpack` applies deletion before writing, so a destination can unpack a base into an empty folder and then its delta.
- **Undo copies.** The run's undo folder (`.noura/undo/<run-id>/` in the workspace) travels under `undo/` in the same archive, so Undo run works on whichever device holds the run. The copies never sync as workspace files.
- **Paths and symlinks.** Entries record symlinks as links, never following them, and the unpacker refuses any path with `..`, an absolute path, a backslash or NUL, a tar entry missing from its index, duplicate entries, an entry whose hash differs from the index, or a symlink whose target resolves outside the archive root. It checks every parent component is a real directory before writing and writes files through a temporary sibling and rename, so no archive entry writes through a symlink outside the destination.
- **Hashes.** `check_hash` and `RunArchiveHashes` compare an archive's or browser state's BLAKE3 hash with the hash named by the run record before unpacking or importing. A mismatch is refused with `HashMismatch`.
- **Run blobs and browser state.** A run blob's blob ID is the first 16 bytes of its archive's hash, so the run record's hash locates the blob; its key is wrapped per recipient card (`sync_key_envelope::v2::wrap_blob_for_cards`) and its ciphertext uses the attachment blob format. A browser's `StorageState` is serialized as JSON, hashed, encrypted under the Orb key and stored in the Orb's browser-state slot; a fresh profile imports it on the next run, and a browser that reports a cookie change exports again. A runner can pre-fetch a base archive for an active run an executor could take over; the switch that turns this on is ticket 31's. An archive above the plan's largest file fails to upload with `file_too_large`, and the run reports itself unable to move with that size.

## The policy

`Policy::new(folders)` holds ADR 0011's table for one run:

| Path | Access |
|---|---|
| The run's scratch folder | Read and write |
| The staged workspace, added with `with_stage` | Read, and write inside the Orb's `writes` |
| The toolchain cache, added with `with_read_and_run` (ticket 24) | Read and run |
| System and application folders | Read and run |
| Everything else: your home folder, the rest of the app data, other runs, credential stores | Denied |

Each backend reads its own system folders: `/usr`, `/bin`, `/System` and `/Library` on macOS, `/usr`, `/bin`, `/lib` and `/etc` on Linux, and `C:\Windows` and the Program Files folders on Windows. The policy adds the application folders that exist outside those: `/Applications`, `/opt/homebrew`, `/usr/local`, `/opt/local` and `/nix` on macOS, and `/usr/local`, `/opt` and `/nix` on Linux. On macOS it also denies `~/.ssh`, `~/.aws`, `~/.gnupg`, `~/.kube`, `~/.docker`, `~/.netrc`, `~/Library/Keychains` and `~/Library/Cookies` outright, because Seatbelt lets a command list folder names it can't read.

A sandboxed command can't read or write the clipboard or send input to other windows. On Windows it may make Win32k system calls, because `git.exe` and PowerShell load `user32.dll` and fail to start without them; ProcessContainer still keeps its windows apart from yours.

Every command gets the same environment, sandboxed or not:

- **`PATH`**: the policy's own entries, the system folders, then the entries of Noura's own `PATH` that lie inside a folder the policy allows
- **`HOME`, `NOURA_SCRATCH`, `NOURA_WORKSPACE` and the temporary folder**: the run's folders, which a start request can't override. On Windows, ProcessContainer points `TEMP` and `TMP` at the AppContainer's own temporary folder, which it creates inside `.home`
- **`PSModulePath`** on Windows: the entries of Noura's own that lie inside a folder the policy allows
- **Locale and time zone**: `LANG`, `LC_ALL`, `LC_CTYPE` and `TZ` when Noura has them, and on Windows the system variables programs need, such as `SystemRoot` and `PATHEXT`

No other variable of Noura's process reaches a command.

## The staged workspace

A command never writes your workspace folder on disk (ADR 0011). `orb_runtime::Stage` keeps a copy of the files the Orb may read and write in the run's `workspace/` folder, and `local-core` brings what commands change there into your files. The runtime owns the copy and its record; `local-core` chooses what to stage and decides what to do with each change.

```text
local-core   stage_sources: what the Orb may reach
   │
orb-runtime  Stage::sync, then the command, then Stage::diff
   │
local-core   write_back: refuse, hold for an approval, or apply
```

### What the stage holds

`WorkspaceEngine::stage_sources(scope)` walks the workspace as the file tree lists it and returns the files and folders under the Orb's `reads` and `writes`, and its own folder. A `StageScope` names the Orb's file and both reaches, as paths that `app-core` resolves from the Orb's links (ticket 23): `Reach::Everything` for `writes: '*'` or empty `reads`, or a list of files and folders. The walk leaves out:

- symlinks, and every dot folder and dot file, such as `.noura` and `.agents`, with two exceptions below
- `node_modules` and `target` at the top, and files the Ignored files list hides
- the `Chats` folder and other Orbs' folders
- files that live only in iCloud for now

Two kinds of dot folder join the stage whole: the `.git` of each staged folder the Orb's `reads` or `writes` reach, so `git status`, `log` and `diff` work in a staged project, and the folders the scope names in `hidden`, which `app-core` fills with the folder of each skill that's on. Commands only read them.

`Stage::open(folders, writable)` opens the stage, or creates it empty, and `Stage::sync(sources)` copies each file into it. On macOS the copy is an APFS clone, on Linux a reflink where the file system has them (Btrfs, XFS), on Windows a block clone on ReFS and Dev Drives, and a plain copy elsewhere, as when the app data and the workspace sit on different disks. The stage opens each source without following a symlink. It records each file's BLAKE3 revision, the workspace revision format, along with a stamp of the staged copy and of the workspace file: size, modification time, change time and file ID.

`Stage::grant()` then gives `Policy::with_stage` the stage's folder and the paths commands may write: the folders and files the Orb's `writes` reach that exist in the stage, or the whole stage for `writes: '*'`. For a `writes` entry that names a file the workspace doesn't hold yet, it grants that file's nearest folder in the stage, so a command can create the file; the write-back applies only that file and holds anything else a command writes beside it. The grant also lists each staged dot folder as read-only. Each sandbox backend lets the deepest path's grant win, so a command reads the whole stage, writes only those paths, and writes nothing in a `.git` or a skill's folder. The `stage::reads_stay_read_only` and `stage::dot_folders_stay_read_only` tests check it on each runner with a sandbox.

### Refreshing before each command

Call `Stage::sync` with fresh sources before each command. A file whose workspace stamp changed since staging gets cloned again, and one that left the workspace leaves the stage. A staged file a command changed, and a change waiting for an approval, stay as they are until the write-back settles them.

### What a command changed

After each command, `Stage::diff()` compares the stage with its record and lists, sorted by path:

- **Created**: a file the record doesn't hold, with its revision
- **Edited**: a file whose stamp changed and whose revision differs from the recorded one
- **Removed**: a recorded file that's gone
- **NewFolder**: a folder the record doesn't hold
- **Refused**: something that never reaches the workspace: a symlink or other reparse point, a file with more than one hard link, a name that isn't UTF-8, or a device, socket or pipe

Writing a file's own bytes again changes its stamp but not its revision, so it isn't an edit.

### Writing back

`WorkspaceEngine::write_back(stage, scope)` settles each change, on the thread that holds the run's scope (`open_run_scope`) for the command's call, and fails with `run_scope_required` otherwise. Each change gets one of three outcomes:

- **Refused**: the change never reaches the workspace, and the result names it with a reason. That covers what the diff refused, the file tools' name rules (`agent_path_refusal`, minus its file type rule, since commands write any kind of file), `node_modules` and `__pycache__` at any depth, ignored files, other Orbs' folders, a symlink on the workspace path, files over 1 GB, and Orbs, run records and chats by their declared type. A refused folder goes whole, under one reason. The stage gets the workspace's copy back when it held one, and loses the path otherwise, so a refused change never brings in a file the Orb couldn't read.
- **Held**: the change waits for an approval: every removal (`delete`), a write outside the Orb's `writes` (`write_outside`), and a write to an Orb's `Memory.md`, `Heartbeat.md` or linked memory (`instruction_surface`). The stage keeps it, a refresh leaves it alone, and the next diff doesn't list it. The write-back raises no question of its own. `app_core::approvals::held_change_facts` turns each held change into the gate's `Touch::Delete`, `Touch::WriteOutside` or `Touch::InstructionSurface`, and ticket 23 raises it for the `noura__run` call, so it asks through the same approval records as a tool call, or runs at once under Full access. `WorkspaceEngine::apply_held` applies an approved change, and `drop_held` puts the workspace's copy back in the stage.
- **Applied**: the change reaches the workspace through a revision-checked durable write. A new Markdown file becomes a note with a fresh stable ID, as does one whose `id` another file holds, such as a copy made with `cp`. An edit to a note keeps its `id` and `type`, and its frontmatter when the new text has none; an edit that names another ID fails with `identity_changed`, and frontmatter that doesn't parse with `frontmatter_invalid`. A removal you approved moves the file to the Trash.

When the workspace file no longer holds the revision the stage recorded, you changed it while the command ran: your version stays, and the command's lands beside it as `<name> (conflict).<ext>`, then `(conflict 2)` and on. A note's conflict copy gets a fresh stable ID. A removal of a file you changed keeps your file.

Each change reaches the run's activity log, with its undo copy, before its bytes reach the disk, and both are durable before the next change starts. Undo run takes back a command's changes as it takes back the file tools' writes. A move reads as a removal, which asks, and a new file, which gets its own ID while the old file stays.

### After a quit

`Stage::begin_write_back` leaves a `writing-back` marker in the run's folder, and `finish_write_back` removes it once every change has settled. At launch, `Stage::interrupted(app_data)` lists the runs whose write-back a quit cut short, and calling `write_back` again finishes them. Nothing applies twice:

- A change whose bytes the workspace already holds counts as done.
- New notes and conflict copies take stable IDs derived from the run, the call, the path and the staged bytes, so a second pass finds the file the first one wrote.
- A change line logged before a quit, whose write never happened, gets taken back before the change logs it again.

The stage's record is a snapshot in `stage.json` plus one JSON line per change in `stage.<n>.log`, each synced before the call returns. Each snapshot starts a new log, so a log a quit left beside a newer snapshot is never read. A stage whose record is missing or unreadable starts again empty, and a staged file a sync cloned but didn't record before a quit is kept only when it holds the workspace's bytes.

### Speed and disk use

The `stage::staging_a_large_folder` benchmark stages 10,000 files totalling 1 GB. On an Apple silicon Mac it took 0.9s and about 4 MB of disk, since APFS clones share the files' blocks until a command changes them; a refresh with no changes took 0.09s and a diff 0.03s. CI runs it on `macos-latest` in the `extras` job and reports the numbers without failing on them.

## Network

A sandboxed command can open no connection except to its egress proxy, a loopback port that the start request or `Policy::with_proxy` names. Without a proxy, a command has no network, and a host name doesn't resolve either, so a command can't leak data through DNS queries. `mxc-sdk` sets `HTTP_PROXY`, `HTTPS_PROXY` and `ALL_PROXY` for the command, and clears `NO_PROXY`.

Each start request names the command's own proxy in `proxy`: the loopback address of the command's proxy pass, which replaces the policy's proxy for that command. The sandbox lets the command reach that port and no other, so the port tells the proxy which command and run a request comes from. The proxy URL carries no credential, because bubblewrap passes it on its command line, which every local user can read in `/proc`; `mxc-sdk` refuses a proxy URL with a password for that reason. An address off loopback fails with `ProxyNotLoopback`.

Each backend reaches the proxy its own way:

- **Seatbelt**: allows outbound connections to `localhost` on the proxy's port only
- **bubblewrap**: puts the command in its own network namespace behind slirp4netns, with iptables rules that pass only the proxy's port
- **ProcessContainer**: needs loopback ingress allowed for a proxy without a package identity, as Noura's is, and the Windows Filtering Platform limits outbound traffic to the proxy's port

Full access skips the proxy.

## The egress proxy

`local_core::egress_proxy` runs the proxy that every sandboxed command and each Orb's browser reach the network through (ADR 0011). Each pass listens on a port of its own on `127.0.0.1` and takes two kinds of request, one per client connection:

- **`CONNECT host:port`**: a tunnel. The proxy sees the host and port, and nothing inside, so HTTPS stays end to end.
- **An absolute `http://` URL**: the proxy sends the request on in origin form, with the target's own `Host`, `Connection: close`, and no proxy or hop-by-hop headers. It forwards a body of known length and refuses a chunked request body.

Anything else gets a `501`.

### Runs and passes

Ticket 23 opens a `ProxyRun` for each run, with the Orb's `network` field and a callback for hosts to ask about. The run hands out passes:

- **`open_command()`**: one pass per command, in command mode
- **`open_browser()`**: one pass for the run's browser, in browser mode

Each pass gets a fresh loopback port, which ticket 23 passes to the command as `StartRequest::proxy`. The port is the pass's credential: the sandbox lets a command reach only the port its policy names, so a command can't use another command's pass, and a pass carries only its own run's grants. Dropping the pass closes its port and its open connections, and dropping the run does the same for each of its passes. The proxy never hands out any of the 4,096 latest ports again, so a process left over from an ended command can't reach a newer pass that got its old port.

### Which hosts pass

The proxy decides on the host before it resolves anything:

| Mode | A host passes when |
|---|---|
| Command | The Orb's `network` field lists it, an approval during the run allowed it (`ProxyRun::allow`), or it's a package index |
| Browser | It's a public name or a public address |

A `network` entry `*.example.com` covers every name under `example.com`, as the workspace format defines the field. The package indexes start as `pypi.org`, `files.pythonhosted.org` and `registry.npmjs.org`. `EgressProxy::set_package_indexes` replaces them with the list the toolchain manifest names (ticket 24).

In command mode, a host that doesn't pass fails at once with a `403`, and the run's callback hears the host and port once per host and run. Ticket 23 turns that into an approval request; once you allow the host, the model runs the command again. The proxy never resolves a refused name, so a refused request sends no DNS query.

### Addresses the proxy refuses

In both modes, the proxy refuses a host when it's a local name (`localhost`, `*.localhost`, `*.local` or a name without a dot) or an address in a local range. It then resolves an allowed name and refuses the request if any answer is in one. A name that resolves to a public and a private address fails, since the next lookup could pick either. The ranges are web access's own: loopback, private, link-local (which holds the cloud metadata address `169.254.169.254`), carrier-grade NAT, unique local IPv6, multicast, reserved, and IPv6 addresses that carry one of these IPv4 addresses. The proxy connects to the address it checked and never resolves the name again.

A redirect reaches the proxy as a new request, so each hop gets the same checks: a public page that redirects to `http://10.0.0.1/` fails at the second request.

### What the runtime learns

Each pass records the hosts its holder tried, each once, with the refusal when there was one, up to 256 entries. `ProxyPass::network_use()` returns the record, and `reached_network()` says whether the command sent anything through the proxy, a refused attempt included. `connected()` says whether the proxy connected it to a server, and only then does Noura label the command's output untrusted: a command whose every connection was refused read nothing from outside.

A refused request gets a status and a reason, in the status line and the body:

| Refusal | Status | When |
|---|---|---|
| `NotGranted` | 403 | Command mode, and the run hasn't allowed the host |
| `LocalAddress` | 403 | A local name, or an address in a local range |
| `TooManyTunnels` | 503 | The run already holds its limit of open connections |
| `Unresolved` | 502 | The name didn't resolve within 10 seconds |
| `Unreachable` | 502 | No resolved address accepted a connection within 30 seconds |
| `Unsupported` | 501 | Neither `CONNECT` nor a plain `http://` request the proxy forwards |

Python shows the reason of a refused tunnel; curl shows only its status. Ticket 23 adds the record's refusals to the command's result, so the model sees the reason either way.

### Connection limits

Each run holds at most 256 open connections, tunnels and plain requests together. A connection that carries no bytes for 5 minutes closes. The one exception is a request to Noura's own bridge, which `noura-mcp` uses: its answer can wait for your approval as long as the command runs. These requests have a limit of their own, 64 for each run, so they take none of the 256 connections and those take none of theirs. Only Noura sets where that route leads, and a command can't tunnel through it. When the program that asked goes, the proxy closes its connection to the bridge. A client gets 30 seconds to send its request head, which may hold 16 KiB, and the proxy keeps at most 512 connections waiting for one across every pass.

### Credentials on the host

`InjectedCredentials` lets the proxy add headers, such as an API key, to plain HTTP requests for a given host, in place of any header of the same name the client sent. Nothing adds any yet, since tunnels hide their headers. MCP servers don't need it, because Noura calls them itself.

### Known limits of the proxy

- **Programs outside the sandbox**: a pass's port has no password, so a program that runs as you outside the sandbox, such as a Full access command, could use a pass while it's open. Such a program already has your network without the proxy.
- **Domain fronting**: inside a tunnel, a client can send a TLS server name or a `Host` header other than the host it named in `CONNECT`. A server that hosts several sites, as a CDN does, could then serve a site the run never allowed. Cloudflare and Amazon CloudFront refuse such requests, and the proxy can't see inside a tunnel without decrypting it.
- **System trust on macOS**: Seatbelt keeps commands from reaching `trustd`, the service that checks certificates against the system's trust settings, because `trustd` fetches certificate addresses outside the proxy. Programs that verify certificates through it fail. macOS's own `curl` fails for roots missing from `/etc/ssl/cert.pem`, and pip 24.2 and later fail unless run with `--use-deprecated=legacy-certs`. Programs with their own roots, such as Node and npm, work.

## Toolchains

`orb_runtime::toolchains` gives runs Chrome for Testing, Python, uv and Node, pinned per platform by one manifest that Noura signs (ADR 0011). A device downloads a toolchain the first time a run asks for it and keeps it in a cache that every run on the device shares.

### The manifest

The manifest is a JSON document. For each platform (`macos-arm64`, `macos-x64`, `windows-x64`, `windows-arm64`, `linux-x64` and `linux-arm64`) it names each tool's version, the program to run, and the parts to download. Each part has an `https://` address, an exact size, a BLAKE3 hash, an archive format (`zip` or `tar.gz`) and the folder it unpacks into. The manifest also holds:

- **`version`**: a number that grows with each published manifest
- **`min_chrome`**: the oldest Chrome a run may keep using (ticket 25)
- **`package_indexes`**: the hosts the egress proxy lets every command reach, passed to `EgressProxy::set_package_indexes`

`toolchains/source.json` holds the same document without sizes and hashes, with the SHA-256 hash the publisher states where one exists. `noura-toolchains build` downloads each part, checks that hash, and writes the manifest. [Releasing](../releasing.md#publish-the-toolchain-manifest) covers signing and publishing.

The client accepts a manifest only when its minisign signature verifies under the key in `MANIFEST_PUBLIC_KEY`, it parses with no field this build doesn't know, and its version is newer than the one the device holds. The same version with other contents fails too. A build without a key verifies nothing, and every toolchain is unavailable there.

### What the manifest pins

| Tool | macOS and Linux | Windows |
|---|---|---|
| Chrome | Chrome for Testing, including Google's `linux-arm64` build | Chrome for Testing `win64`, which runs under emulation on `windows-arm64` |
| Python | python-build-standalone, stripped | The Python Software Foundation's embeddable Python, with pip unpacked into `Lib/site-packages` |
| uv | Astral's release | Astral's release |
| Node | The official build from nodejs.org | The official build from nodejs.org |

On Windows, Python, Node, uv and Chrome carry valid Authenticode signatures, so Smart App Control lets them run. Chrome runs its network service and other helpers in AppContainer sandboxes, which can read Chrome's folder only when its ACL allows it. Chrome's installer grants that; an unpacked Chrome for Testing in your app data doesn't have it, so the network service fails to start and no page loads. After unpacking Chrome on Windows, the client runs Chrome's own `setup.exe --configure-browser-in-directory=<folder>`, as Puppeteer does, which applies the installer's grants. It runs before the folder moves into place, and a failure is logged and leaves Chrome as it is. The embeddable Python ignores `site-packages` until its `._pth` file names it, so the client adds `Lib\site-packages` and `import site` to that file when it unpacks Python.

### The client

`ToolchainClient::open(app_data, options)` opens the cache in `<app data>/toolchains/` and the manifest it holds there, if that still verifies. Noura calls `keep_fresh()` once at launch: it fetches the manifest at once, then every 24 hours, and an hour after a failure.

Each run opens a `RunToolchains` and asks it for a tool with `ensure(tool)`:

1. The client finds the tool's entry for this platform in the manifest. A toolchain's identity is the BLAKE3 hash of its entry, and its folder is `toolchains/<id>/`.
2. When that folder exists, the run uses it.
3. Otherwise the client takes a lock for that identity, in this process and on disk, so two runs never unpack one toolchain twice. It downloads each part into `.downloads/`, counting bytes as they arrive and checking the hash at the end. A part whose size or hash differs from the manifest is deleted and never unpacked.
4. The client unpacks the parts into a staging folder, checks that the program exists, and renames the folder to `toolchains/<id>/`.

A run keeps the build it first used of each tool, even after a newer manifest arrives. `RunToolchains::used()` returns the manifest version and each toolchain's version, identity and program, for the run's checkpoint (ticket 29). `prefetch(platform)` installs every toolchain of a platform, for a runner image (ticket 33) or a setting that fetches them ahead.

When the device can't get a toolchain, as offline, `ensure` fails with `toolchain_unavailable` and names the tool. Toolchains already in the cache keep working.

### Unpacking

Every archive entry must stay inside the toolchain's folder. An absolute path, a `..` or a symlink whose target leaves the folder fails the whole install, and the client writes symlinks after every file, so no file lands through one. Device files and other special entries are skipped. Windows toolchains hold no symlinks.

### Removing unused toolchains

Each `ensure` records the time in `toolchains/<id>.used`. `collect_garbage()` removes each toolchain no run used for 30 days, unless an open run still holds it, and the leftovers of installs that stopped more than a day ago.

### Smart App Control

On Windows 11, Smart App Control lets only signed or reputable code load. A Python package with an unsigned native extension fails to import while it's on. `smart_app_control::state()` reads whether it's on, and `smart_app_control::explain(output, state)` returns a reason for a command whose output shows Windows' application control error, so ticket 23 can put that reason in the command's result instead of a bare `ImportError`.

## The browser

`orb_runtime::browser` runs each Orb's browser (ADR 0011): Chrome for Testing from the toolchain cache, headless, with a profile of its own and Chrome's own sandbox on. Chrome runs outside the command sandbox. The controller decides nothing about approvals; the browser tools ([The page tools](#the-page-tools)), the browser pane, run blobs and the relay call it.

Each running session records the build it started, `Browser.getVersion`'s `product` without `Chrome/`. `use_run` closes Chrome when the run names another executable or proxy, so a new run starts on the newest build the manifest pins and reopens its tabs. `restart_below_floor(min_chrome, run)` compares the running build with `min_chrome`: below the floor, and with another build to move to, it exports the storage state, closes Chrome, starts the run's build and imports the state, so the sign-ins and tabs survive; at or above the floor it leaves Chrome running. `app-core` calls it at each tool call's step boundary, after ensuring the manifest's Chrome. The `Chrome updates` workflow and the manifest's `min_chrome` are described in [Releasing](../releasing.md#chrome-updates).

### One browser per Orb

`OrbBrowser::open(config)` opens an Orb's browser on this device. Its profile lives in `<app data>/orbs/<orb-id>/browser`, a folder only you can open on macOS and Linux, and a lock file beside it keeps a second Noura process from opening the same browser. An Orb ID follows the run ID's rules.

A run hands the browser what it needs with `use_run(BrowserRun)`:

- **`chrome`**: the executable from `RunToolchains::ensure(Tool::Chrome)`
- **`proxy_url`**: the URL of the run's browser pass, `ProxyRun::open_browser()`
- **`scratch`**: the run's scratch folder; downloads go to `downloads/` inside it

Chrome starts on the first call that needs it. A run with another proxy closes it, and the next call starts it with the new run's pass and reopens the tabs.

### How Chrome starts

The controller starts Chrome with these flags and no others:

| Flag | Why |
|---|---|
| `--headless` | Full Chrome in its headless mode, on every device |
| `--remote-debugging-pipe` | CDP over two pipes; no debugging port exists |
| `--user-data-dir=<profile>` | The Orb's own profile |
| `--proxy-server=<pass>` | Every request goes through the egress proxy in browser mode |
| `--proxy-bypass-list=<-loopback>` | Chrome otherwise sends loopback addresses around the proxy |
| `--force-webrtc-ip-handling-policy=disable_non_proxied_udp` | WebRTC otherwise sends UDP around the proxy |
| `--no-first-run`, `--no-default-browser-check`, `--disable-default-apps` | No first-run pages |
| `--window-size=1280,800` | The viewport the live view shows |
| `--use-mock-keychain` (macOS), `--password-store=basic` (Linux) | You never see a keychain or secret service prompt from an Orb's browser; see [Keeping the profile private](#keeping-the-profile-private) |
| `--disable-features=AutoDeElevate` (Windows) | Chrome started from an elevated process relaunches itself unelevated and would leave the pipes behind; Playwright turns it off too |
| `about:blank` | The first tab opens blank |

On macOS and Linux, Chrome reads commands on file descriptor 3 and writes on 4, and leads a process group of its own, so stopping it ends every helper. On Windows, the two pipes are handles that `--remote-debugging-io-pipes` names, inherited through a handle list that holds only the pipes and `NUL`, so no other process the app starts at the same moment inherits them. Chrome runs in a job object assigned at creation. That spawner comes from agent-browser ([provenance](../provenance/agent-browser.md)), without its private desktop: Chrome's network service runs in a low-privilege AppContainer sandbox and couldn't start on a desktop created with the default access list.

The CDP client is the controller's own: two threads read and write NUL-ended JSON messages, and commands for a tab carry its flat `sessionId`. It types the 30 or so methods it sends by hand rather than through `chromiumoxide_cdp`, a 650 KB generated crate.

### Keeping the profile private

Chrome normally encrypts a profile's cookies with a key it keeps in the system's credential store: the keychain on macOS, the secret service on Linux, DPAPI on Windows. On macOS the first read pops up "Google Chrome for Testing wants to use your confidential information stored in Chromium Safe Storage in your keychain", from a browser you never see; on Linux the secret service may be locked or missing, as on a runner. So on those two systems the controller starts Chrome with `--use-mock-keychain` or `--password-store=basic`, as Playwright does. You never see a prompt, and Chrome never touches your keychain or secret service. `browser::CREDENTIAL_STORE_ARGS` holds these flags, and every test that starts Chrome itself passes them too. Windows keeps DPAPI, which never asks.

The trade-off: with those flags, Chrome encrypts cookies with a fixed key that every Chromium build knows, so anyone who can read the profile folder can read its cookies. The folder's permissions protect them instead:

- **macOS and Linux**: `orbs/`, `orbs/<orb-id>/` and the profile are owner-only (`0700`). Chrome starts with a `umask` of `077`, so every folder it creates is `0700` and every file `0600`. Opening a browser tightens an existing profile to the same modes.
- **Windows**: the app data folder sits in your user profile, whose inherited ACL grants SYSTEM, the Administrators group and you, and no broad group such as Everyone or Users. The profile inherits it.

The profile never lives in the workspace. An exported `StorageState` is a credential too; ticket 30 encrypts it before a run moves. `browser::profile_stays_private` checks the flags, the modes of every folder and file Chrome wrote, and on Windows that no broad group appears in the profile's ACL.

### Tabs

The controller lists tabs by number. A number stays the same when Chrome restarts and the tab reopens, so the model's references survive a crash. `open_tab` creates the page on its address and returns once the tab exists, while the page may still load; `navigate` returns once the new page commits. The first `open_tab` takes the number of the blank tab Chrome started with, which then closes. The controller never sends a load to a page that's still committing its first blank page, because on Windows that late commit cancels the load. Tabs a page opens itself join the list with a `TabOpened` note. `open_addresses()` returns the addresses without starting Chrome, for a move.

The model's calls are `tabs`, `open_tab`, `navigate`, `close_tab`, `switch_tab`, `active_tab`, `input`, and `call`, which sends a CDP command to one tab for ticket 27's tools. `call` refuses the `Browser`, `Target`, `Storage`, `Fetch`, `Security`, `SystemInfo` and `Tethering` domains, `Page.navigate`, the screencast commands, the cookie commands of `Network` and `Network.loadNetworkResource`, since the controller's own calls cover them or they load addresses no page asked for.

### Addresses the browser opens

`open_tab` and `navigate` take `http`, `https` and `about:blank`. They refuse anything else with `blocked_url`: files, Chrome's own pages (`chrome://`, `devtools://`, extensions), `view-source:`, `javascript:` and `data:`. The model reads workspace files with its file tools, not the browser.

Chrome itself keeps web pages from opening files or its own pages. If a tab lands on one anyway, the controller sends it back to `about:blank` and leaves a `Blocked` note.

The runtime research proposed `file://` pages from the workspace, with `Fetch` interception on each tab failing any other file. On Windows Server 2025 a navigation to a workspace file under that interception never finished, so files stay out. A later ticket that wants workspace pages in the browser can serve them under a made-up `https` origin that the controller answers with `Fetch.fulfillRequest`, reading each file itself.

### Downloads

`Browser.setDownloadBehavior` saves downloads into `$NOURA_SCRATCH/downloads` under a temporary name. Once one finishes, the controller renames it to the name Chrome suggests, adding ` (2)` and up instead of replacing a file, and leaves a `DownloadFinished` note with the path and size. A download that declares more than 500 MB, or streams past it, is cancelled at once with a `DownloadCancelled` note that gives the reason.

### The live view and taking over

`live_view(options)` streams the active tab with `Page.startScreencast`. It follows tab switches and restarts, and stops when the `LiveView` drops. Chrome sends a frame only when the page paints and waits for each acknowledgment, so the controller paces the stream by acknowledging no faster than `max_fps`. Each `Frame` holds the JPEG, the viewport size in CSS pixels, the address, who has control, and the Orb's cursor, which is where the model's last mouse event went.

`take_over()` gives you control and returns a `Takeover`. The controller counts each time you hand control back, which a call waiting for you to sign in or pay watches. Its `input` sends your mouse, wheel, key and text events to the active tab with `Input.dispatchMouseEvent`, `Input.dispatchKeyEvent` and `Input.insertText`. While it exists, the model's calls wait; dropping it, as Done does, hands control back. A second `take_over` fails with `already_taken_over`. Input events use CSS pixels, so the pane maps a point in the image by the ratio of the viewport width to the image width.

### Sign-ins

`export_state()` returns a `StorageState` in Playwright's format with the open tabs added: every cookie through `Storage.getCookies`, HttpOnly and session cookies included, and the local storage of each origin a tab visited or a cookie names, up to 200 origins. Chrome reads an origin's local storage only from a page of that origin, so the controller opens a tab of its own, loads the origin there and answers the request itself through `Fetch` with an empty page. No server hears it. Service workers are bypassed.

`import_state(state)` closes Chrome, deletes the profile, starts Chrome on a fresh one, sets the cookies with `Storage.setCookies`, writes each origin's local storage the same way, and then reopens the tabs, so the pages find both. A host-only cookie is set by URL, which keeps it host-only.

A `StorageState` is a credential. Its `Debug` output shows counts only; keep it out of workspace files, logs and SQLite, and encrypt it before it leaves the device (ticket 30).

When a tab submits a form (any `POST`) and a response within the next 60 seconds sets a cookie, before the tab loads another page, the controller sends `BrowserEvent::CookiesChanged` with the tab's host. The app exports the storage state and replaces the Orb's browser-state blob in the sync server's slot then, and again when the run ends while its lease is held. A fresh Orb profile on another device downloads the slot before its first browser call and imports it, so the Orb starts signed in.

### Crashes and idle time

When Chrome stops on its own, the controller sends `BrowserEvent::Crashed`. The run's next call starts Chrome with the same profile, reopens the tabs under the same numbers, and leaves a `Reloaded { reason: Crashed }` note for the model: anything typed into a page is gone.

Chrome closes once nothing used it for 5 minutes, on the clock in `BrowserConfig`, which tests replace. While you hold control it stays open. The next call starts it again and leaves a `Reloaded { reason: Idle }` note. Closing ends every Chrome process, and the controller kills what's left after 10 seconds.

### Notes and events

`take_notes()` drains what the model should hear with its next browser result: reloads, finished and cancelled downloads, blocked addresses and tabs pages opened. `events()` streams `BrowserEvent`s for the pane, the relay and run blobs: `Started`, `Closed`, `Crashed`, `CookiesChanged`, `Download`, `Control` and `Tabs`.

### The page tools

`browser::page` holds what the browser tools do in a tab, behind the `Pages` trait that `app-core` calls and tests replace with a fake. `PageTools` implements it over an `OrbBrowser`, through the same CDP session as the controller, and every call waits while you have control.

- **Snapshots** come from `browser::snapshot`, adapted from agent-browser's `snapshot.rs` and its reference map in `element.rs` ([provenance](../provenance/agent-browser.md)). Before a snapshot, the page tools wait until the page loaded and stopped adding elements, for up to two seconds, so a table a script draws shows. A snapshot reads `Accessibility.getFullAXTree`, `DOM.getDocument` with `depth: -1` and `pierce: true` for each element's tag and attributes, and agent-browser's scan for elements a page made clickable without a role. It fails with `page_changing` when the page navigated meanwhile. It covers the top document; a frame's content stays out.
- **References** bind to the tab, the loader of the document and the element's backend node. Before an action, the page tools check each of the three and the element's role and name through `Accessibility.getPartialAXTree`, then scroll the element into view and take the centre of its content box. A click whose point reaches another element fails with `not_actionable`.
- **Actions** send input through the controller, so the pane shows the Orb's cursor. Typing focuses the field, selects what it holds and inserts the text with `Input.insertText`. A pick sets a `<select>`'s option and sends `input` and `change`. An upload calls `DOM.setFileInputFiles` on a file field with paths `app-core` checked. Back uses the tab's navigation history. After an action, the page tools wait half a second for a document request of the main frame, and when one comes, for the new document to load. A download the action started finishes into the notes within a minute, or the call returns without it.
- **Sensitive fields** are inputs, text areas, lists and editable elements whose type, `autocomplete`, `data-sensitive` or `data-private`, name, ID, label or placeholder say they hold a password, a payment card's details or a one-time code. A snapshot leaves out their values and their children, and marks them hidden. `type` and `select` refuse them, and `press` refuses while the focus is in one, or in a frame, with `sensitive_field` or `frame_focused`.
- **Screenshots** capture the viewport as PNG with `Page.captureScreenshot`, paint black the border box of each sensitive field and of each frame whose address is on another site, and cut the image to an element's box when the call names one.
- **Sites**: `site_of(url)` gives a page's registrable domain by Mozilla's public suffix list, through the `psl` crate, or its host when it has none, such as an address.

The page tools' tests, `pages::`, drive Chrome against fixture sites like the controller's tests, and the `Toolchains` workflow runs them with `browser::`.

### Memory

On a MacBook with Apple silicon, Chrome 159 with one simple page uses about 233 MB of physical footprint across 8 to 10 processes, as macOS's `footprint` tool counts it. Summed resident memory reads about 600 to 850 MB because the processes share pages. ADR 0011's budget of 0.5 to 1 GB per active Orb browser holds.

## Limits

Each command runs for 10 minutes at most, unless the start request sets its own time. At the limit, the runtime terminates it as `terminate` does and reports `timed_out`. `mxc-sdk` has its own timeout 30 seconds later, as a backstop.

Memory has a cap where the platform offers one, 16 GiB by default:

- **Linux**: `RLIMIT_AS`, the address space, set with `ulimit -v` in the sandbox and `setrlimit` under Full access. The default is high because runtimes such as V8 reserve address space they never use.
- **Windows**: the job object's committed memory. The runtime puts the process in its own job right after it starts, nested in `mxc-sdk`'s job when sandboxed.
- **macOS**: no cap, because macOS doesn't enforce `RLIMIT_AS`

## Terminate

`terminate` ends the whole process group. On Unix, it sends SIGTERM to the group, waits 2 seconds, then sends SIGKILL to whatever is left. Under bubblewrap, `bwrap` belongs to the group, so SIGTERM ends `bwrap` and the kernel ends every process in its namespace. On Windows, the runtime ends the job object's processes at once, since Windows has no SIGTERM.

After a process exits, the runtime waits up to 300 ms for output that children still hold open, then stops reading and reports the exit.

## Whether this computer can sandbox

`probe()` returns `Sandboxed`, or `Unavailable` with a reason and a detail for the diagnostic log:

| Reason | When |
|---|---|
| `WindowsTooOld` | Windows before 11 24H2 build 26100.9278: Windows 10, Windows 11 before 24H2, and 24H2 or 25H2 before update 9278 |
| `MacosTooOld` | macOS before 15 |
| `NoUserNamespaces` | A trial `bwrap --unshare-user` fails, as on Ubuntu 24.04 with its default AppArmor setting |
| `SandboxCheckFailed` | `mxc-sdk` finds no backend, bubblewrap or the network tools are missing, or a trial command in the sandbox fails |
| `UnsupportedSystem` | A system `mxc-sdk` doesn't cover |

On Linux the probe also requires bubblewrap's proxy-only network, which needs slirp4netns, iptables, `ip`, `nsenter` and `unshare`. Without them a command could run but reach no network at all, so the probe reports `SandboxCheckFailed`.

The probe runs a trial command, so call it once and keep the answer. `probe_with` takes the operating system's version, the user-namespace trial and the `mxc-sdk` check from a `HostChecks` value, which tests replace.

## Programs a run starts

Each `start` resolves `argv[0]` to a path, against the working folder when it has a separator and against the command's `PATH` otherwise, with `PATHEXT` on Windows. The runtime runs that path, and the sandbox records it once per run. When a run moves to another device, the confirmation lists these programs (ticket 31). The record holds the programs a run started directly; a program that a script starts doesn't appear.

## Telemetry

A Windows release build of `mxc-sdk` links Microsoft's signed telemetry component and sends four Required diagnostic events, unless the build sets `MXC_TELEMETRY_COMPONENT_PATH` and leaves it empty. `.cargo/config.toml` sets it empty for every build in this repository, and `crates/orb-runtime/build.rs` fails a Windows build that doesn't see that empty value. `orb_runtime::mxc_telemetry_routed()` reports the build's state, and the tests require `false`.

The `orb-runtime-windows-11` CI job runs the telemetry test in a release build while it records the events of `mxc-sdk`'s ETW provider, `Microsoft.MXC`, and the runner's packets. It fails on any event from that provider, and on any packet to the addresses of Microsoft's telemetry endpoints.

## Where the tests run

The policy tests (`sandbox::policy`), the limits tests (`sandbox::limits`) and the process tests run against this computer's sandbox, and the process tests also run under Full access. `NOURA_SANDBOX_EXPECTED` tells them what the runner must report: with `sandboxed`, a runner without a sandbox fails the tests instead of skipping them, and with `unavailable` the tests check that `probe()` says so.

| Runner | Sandbox | Policy tests |
|---|---|---|
| `macos-latest` | Seatbelt | Run |
| `ubuntu-latest`, with `scripts/install-sandbox-deps.sh` | bubblewrap | Run |
| `windows-11-arm` (Windows 11 25H2) | ProcessContainer | Run, in the `orb-runtime-windows-11` job |
| `windows-latest` (Windows Server 2025) | None | `probe()` must report `Unavailable` |

The egress proxy's tests, `local-core`'s `proxy::` module, run on the same runners. They run `curl`, and pip and npm where installed, in the sandbox through the proxy, against a fake resolver and local servers. On Windows Server, without a sandbox, `curl` runs directly with the same proxy URL. An ignored test, `proxy::live_package_indexes`, reaches the real PyPI, npm and `example.com` when you run it by hand.

The toolchain tests, `manifest::` and `toolchains::`, sign fixture manifests with test keys and serve fixture archives from a local server. The `Toolchains` workflow runs the ignored `toolchains::each_platform_starts_its_tools` on `macos-latest`, `ubuntu-latest`, `ubuntu-24.04-arm`, `windows-latest` and `windows-11-arm`, with the real manifest signed by a throwaway key: each platform's Chrome, Python, uv and Node start from the cache and print their versions, and Chrome opens a page headless.

`plugin_guide::the_guide_builds_the_starter` runs in the same workflow. It takes the commands from `crates/app-core/docs/plugins/README.md`, the guide the AI builds plugins from, compiles the starter with the pinned compiler in a folder whose path has a space and an accent, and draws its page. Windows 11 on ARM runs the commands in the sandbox. Windows Server has none, so they run there as under Full access. The guide holds each command for `sh` and for Windows PowerShell, between `<!-- sh -->`, `<!-- powershell -->` and `<!-- end -->` lines, and `crates/app-core/src/ai/docs.rs` gives the model only the ones for its own computer.

The browser tests, `browser::`, drive Chrome for Testing against fixture sites on loopback through the real egress proxy in browser mode, with a fake resolver that gives each fixture a made-up public address. They're ignored in the main suite because they need Chrome from a signed manifest. The `Toolchains` workflow runs them with `--ignored` on the same five runners, after `each_platform_starts_its_tools`, with the manifest in `NOURA_TOOLCHAIN_TEST_MANIFEST`. To run them locally, build and sign a manifest for your platform as that workflow does, point `NOURA_TOOLCHAIN_TEST_MANIFEST` at its folder and `NOURA_BROWSER_TEST_CACHE` at a folder that keeps Chrome between runs. `browser::live_public_page` opens `https://example.com` through the system's network, and you run it by hand. The page tools' tests, `pages::`, run the same way, with `--ignored`, in the same job on the same five runners, and `app-core`'s `browser_tools::` tests that need Chrome follow them on `macos-latest` and `ubuntu-latest`.

`scripts/check-orb-runtime-deps.sh` checks, on every target, that the crate depends on no UI crate and not on `app-core`.

## Known gaps

- The stage holds a project's `.git` but not its other dot files, such as `.gitignore`, so `git status` in the stage lists them as deleted.
- ProcessContainer grants the stage through access control entries on its folders. The `orb-runtime-windows-11` CI job times a command over a stage of 10,000 files against an empty one with `stage::granting_a_large_stage`.

- Seatbelt lets a command list the names in any folder and read `/etc`. The policy denies the credential folders above outright; the list grows as tests find more.
- On Windows, the runtime adds a process to its memory job right after the process starts, so a child it starts in the first moments can escape the memory cap. `mxc-sdk`'s own job still ends it at `terminate`.
- On Windows, the runtime builds one command line from `argv` with the C runtime's quoting rules. `cmd.exe` parses its command line with other rules, so ticket 23 runs commands through PowerShell.
- Inside ProcessContainer, Windows PowerShell 5.1 autoloads no module, so a cmdlet such as `Join-Path` isn't found until a script runs `Import-Module Microsoft.PowerShell.Management, Microsoft.PowerShell.Utility`. PowerShell 7 (`pwsh`) autoloads as usual. Ticket 23 needs one of the two.
