# Orb runtime architecture

`crates/orb-runtime` runs an Orb's commands, one process at a time, in an operating system sandbox, or without one when the Orb has Full access (ADR 0011). This page describes the crate's interface, the folders each run gets, the policy a sandboxed command runs under, and how the runtime decides whether this computer can sandbox commands at all. The crate depends on no UI crate and not on `app-core`; the `noura__run` tool in `app-core` calls it (ticket 23).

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
    scratch/       $NOURA_SCRATCH and the working folder
        .home/     $HOME, and %USERPROFILE% on Windows
        .tmp/      $TMPDIR, and %TEMP% and %TMP% on Windows
```

A run ID holds 1 to 64 ASCII letters, digits, `-` or `_`, so it can't name a folder outside `runs/`. The scratch folder is the only folder a sandboxed command can write. It belongs to the device, not the workspace; a run that moves takes it along as an archive (ADR 0013).

## The policy

`Policy::new(folders)` holds ADR 0011's table for one run:

| Path | Access |
|---|---|
| The run's scratch folder | Read and write |
| The toolchain cache, added with `with_read_and_run` (ticket 24) | Read and run |
| System and application folders | Read and run |
| Everything else: your home folder, the rest of the app data, other runs, credential stores | Denied |

Each backend reads its own system folders: `/usr`, `/bin`, `/System` and `/Library` on macOS, `/usr`, `/bin`, `/lib` and `/etc` on Linux, and `C:\Windows` and the Program Files folders on Windows. The policy adds the application folders that exist outside those: `/Applications`, `/opt/homebrew`, `/usr/local`, `/opt/local` and `/nix` on macOS, and `/usr/local`, `/opt` and `/nix` on Linux. On macOS it also denies `~/.ssh`, `~/.aws`, `~/.gnupg`, `~/.kube`, `~/.docker`, `~/.netrc`, `~/Library/Keychains` and `~/Library/Cookies` outright, because Seatbelt lets a command list folder names it can't read.

A sandboxed command can't read or write the clipboard or send input to other windows. On Windows it may make Win32k system calls, because `git.exe` and PowerShell load `user32.dll` and fail to start without them; ProcessContainer still keeps its windows apart from yours.

Every command gets the same environment, sandboxed or not:

- **`PATH`**: the policy's own entries, the system folders, then the entries of Noura's own `PATH` that lie inside a folder the policy allows
- **`HOME`, `NOURA_SCRATCH` and the temporary folder**: the run's folders, which a start request can't override. On Windows, ProcessContainer points `TEMP` and `TMP` at the AppContainer's own temporary folder, which it creates inside `.home`
- **`PSModulePath`** on Windows: the entries of Noura's own that lie inside a folder the policy allows
- **Locale and time zone**: `LANG`, `LC_ALL`, `LC_CTYPE` and `TZ` when Noura has them, and on Windows the system variables programs need, such as `SystemRoot` and `PATHEXT`

No other variable of Noura's process reaches a command.

## Network

A sandboxed command can open no connection except to the egress proxy, a loopback port that `Policy::with_proxy` names and ticket 21 fills in. Without a proxy, a command has no network, and a host name doesn't resolve either, so a command can't leak data through DNS queries. `mxc-sdk` sets `HTTP_PROXY`, `HTTPS_PROXY` and `ALL_PROXY` for the command.

Each backend reaches the proxy its own way:

- **Seatbelt**: allows outbound connections to `localhost` on the proxy's port only
- **bubblewrap**: puts the command in its own network namespace behind slirp4netns, with iptables rules that pass only the proxy's port
- **ProcessContainer**: needs loopback ingress allowed for a proxy without a package identity, as Noura's is, and the Windows Filtering Platform limits outbound traffic to the proxy's port

Full access skips the proxy.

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

`scripts/check-orb-runtime-deps.sh` checks, on every target, that the crate depends on no UI crate and not on `app-core`.

## Known gaps

- Seatbelt lets a command list the names in any folder and read `/etc`. The policy denies the credential folders above outright; the list grows as tests find more.
- On Windows, the runtime adds a process to its memory job right after the process starts, so a child it starts in the first moments can escape the memory cap. `mxc-sdk`'s own job still ends it at `terminate`.
- On Windows, the runtime builds one command line from `argv` with the C runtime's quoting rules. `cmd.exe` parses its command line with other rules, so ticket 23 runs commands through PowerShell.
- Inside ProcessContainer, Windows PowerShell 5.1 autoloads no module, so a cmdlet such as `Join-Path` isn't found until a script runs `Import-Module Microsoft.PowerShell.Management, Microsoft.PowerShell.Utility`. PowerShell 7 (`pwsh`) autoloads as usual. Ticket 23 needs one of the two.
