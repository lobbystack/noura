//! Output reads, the output cap and terminate, through the executor both
//! modes share. Each test runs under Full access, and in the sandbox too
//! where this computer has one.

use std::time::{Duration, Instant};

use orb_runtime::{OUTPUT_CAP, Output, Sandbox, StartRequest};

use crate::support::{self, finish, powershell, shell};

/// Full access, then the sandbox when there is one.
fn each_mode(test: impl Fn(&dyn Sandbox)) {
    let app_data = support::app_data();
    test(&orb_runtime::full_access(support::policy(&app_data)));
    if let Some(sandbox) = support::sandbox(support::policy(&app_data)) {
        test(&sandbox);
    }
}

#[test]
fn reads_resume_after_a_sequence() {
    each_mode(|sandbox| {
        let argv = shell(
            "echo one; echo two >&2; sleep 0.2; echo three; sleep 0.2; echo four >&2",
            "[Console]::Out.WriteLine('one'); [Console]::Error.WriteLine('two'); Start-Sleep -Milliseconds 300; \
             [Console]::Out.WriteLine('three'); Start-Sleep -Milliseconds 300; [Console]::Error.WriteLine('four')",
        );
        let id = sandbox.start(StartRequest::new(argv)).expect("starts");
        let all = finish(sandbox, id, Duration::from_secs(60)).chunks;
        assert!(all.len() >= 3, "the output came in one piece: {all:?}");
        assert!(all.windows(2).all(|pair| pair[0].seq < pair[1].seq));

        // Reading after any chunk returns exactly the chunks after it.
        for (index, chunk) in all.iter().enumerate() {
            let rest = sandbox
                .read(id, chunk.seq, usize::MAX, Duration::ZERO)
                .expect("reads");
            assert_eq!(rest.chunks, all[index + 1..], "after seq {}", chunk.seq);
            assert!(rest.exit.is_some(), "the read reached the end");
        }

        // A one-byte cap still returns one whole chunk, and the next read
        // goes on from it.
        let first = sandbox.read(id, 0, 1, Duration::ZERO).expect("reads");
        assert_eq!(first.chunks, all[..1]);
        assert_eq!(first.next_seq, all[0].seq);
        assert_eq!(first.exit, None, "more output is left");
        let second = sandbox
            .read(id, first.next_seq, 1, Duration::ZERO)
            .expect("reads");
        assert_eq!(second.chunks, all[1..2]);
    });
}

#[test]
fn output_past_the_cap_drops_oldest_first() {
    each_mode(|sandbox| {
        let argv = if cfg!(windows) {
            powershell("[Console]::Out.Write('x' * 3MB); [Console]::Out.Write('END')")
        } else {
            shell("head -c 3145728 /dev/zero | tr '\\0' x; printf END", "")
        };
        let id = sandbox.start(StartRequest::new(argv)).expect("starts");
        // Wait for the end without reading anything.
        let deadline = Instant::now() + Duration::from_secs(120);
        loop {
            let response = sandbox
                .read(id, u64::MAX, usize::MAX, Duration::from_millis(200))
                .expect("reads");
            if response.exit.is_some() {
                break;
            }
            assert!(Instant::now() < deadline, "the command didn't end");
        }

        let response = sandbox
            .read(id, 0, usize::MAX, Duration::ZERO)
            .expect("reads");
        let (marker, data) = response.chunks.split_first().expect("some output");
        let Output::Dropped { bytes } = marker.output else {
            panic!("the first chunk isn't a drop marker: {marker:?}");
        };
        let mut kept = Vec::new();
        for chunk in data {
            match &chunk.output {
                Output::Stdout(bytes) => kept.extend_from_slice(bytes),
                other => panic!("unexpected chunk {other:?}"),
            }
        }
        assert!(kept.len() <= OUTPUT_CAP, "kept {} bytes", kept.len());
        assert!(
            kept.len() > OUTPUT_CAP / 2,
            "kept only {} bytes",
            kept.len()
        );
        assert!(kept.ends_with(b"xEND"), "the newest output is kept");
        assert_eq!(bytes + kept.len() as u64, 3 * 1024 * 1024 + 3);
        assert!(data.first().is_some_and(|chunk| chunk.seq > marker.seq));
    });
}

#[test]
fn terminate_ends_the_whole_group() {
    each_mode(|sandbox| {
        let id = sandbox
            .start(StartRequest::new(heartbeat(false)))
            .expect("starts");
        let beat = wait_for_heartbeat(sandbox, id);

        let started = Instant::now();
        sandbox.terminate(id).expect("terminates");
        let exit = finish(sandbox, id, Duration::from_secs(30)).exit;
        assert!(exit.terminated, "{exit:?}");
        assert!(started.elapsed() < Duration::from_secs(10));
        assert_stopped(&beat);
    });
}

/// SIGTERM first, then SIGKILL after 2 seconds for a group that ignores it.
#[cfg(unix)]
#[test]
fn terminate_kills_a_group_that_ignores_sigterm() {
    each_mode(|sandbox| {
        let id = sandbox
            .start(StartRequest::new(heartbeat(true)))
            .expect("starts");
        let beat = wait_for_heartbeat(sandbox, id);
        let started = Instant::now();
        sandbox.terminate(id).expect("terminates");
        let waited = started.elapsed();
        // Under bubblewrap, bwrap itself is in the group and ends at
        // SIGTERM, taking its namespace's processes with it. Elsewhere every
        // process in the group ignores SIGTERM, so only SIGKILL ends them.
        if sandbox.mode() == orb_runtime::Mode::FullAccess || cfg!(target_os = "macos") {
            assert!(
                waited >= orb_runtime::TERMINATE_GRACE,
                "SIGKILL came after {waited:?}"
            );
        }
        assert!(
            waited < Duration::from_secs(10),
            "terminate took {waited:?}"
        );
        assert!(finish(sandbox, id, Duration::from_secs(30)).exit.terminated);
        assert_stopped(&beat);
    });
}

#[test]
fn background_child_is_terminated_when_command_exits() {
    each_mode(|sandbox| {
        for redirect_stdio in [false, true] {
            let beat = scratch_of(sandbox).join("beat");
            let _ = std::fs::remove_file(&beat);
            let argv = if cfg!(windows) {
                powershell(
                    "$c = 'Import-Module Microsoft.PowerShell.Management, Microsoft.PowerShell.Utility; $i = 0; while ($true) { $i++; Set-Content -LiteralPath (Join-Path $env:NOURA_SCRATCH beat) -Value $i; Start-Sleep -Milliseconds 100 }'; \
                     $b = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($c)); \
                     Start-Process -NoNewWindow -FilePath powershell.exe -ArgumentList '-NoProfile','-EncodedCommand',$b; \
                     Start-Sleep -Milliseconds 400; \
                     [Console]::Out.WriteLine('done')",
                )
            } else {
                let redir = if redirect_stdio {
                    " </dev/null >/dev/null 2>&1"
                } else {
                    ""
                };
                shell(
                    &format!(
                        "( i=0; while :; do i=$((i+1)); echo $i > \"$NOURA_SCRATCH/beat\"; sleep 0.1; done ){redir} & \
                         sleep 0.3; echo done"
                    ),
                    "",
                )
            };
            let id = sandbox.start(StartRequest::new(argv)).expect("starts");
            let finished = finish(sandbox, id, Duration::from_secs(30));
            assert_eq!(finished.exit.code, Some(0), "{finished:?}");
            assert!(!finished.exit.terminated, "{finished:?}");
            assert!(!finished.exit.timed_out, "{finished:?}");
            assert!(
                finished.stdout.contains("done"),
                "stdout missing done: {:?}",
                finished.stdout
            );
            assert_stopped(&beat);
        }
    });
}

#[test]
fn stdin_reaches_the_command() {
    each_mode(|sandbox| {
        let argv = if cfg!(windows) {
            powershell("$line = [Console]::In.ReadLine(); [Console]::Out.WriteLine('got ' + $line)")
        } else {
            shell("read line; echo \"got $line\"", "")
        };
        let mut request = StartRequest::new(argv);
        request.stdin = orb_runtime::Stdin::Piped;
        let id = sandbox.start(request).expect("starts");
        assert_eq!(
            sandbox.write(id, b"hello\n").expect("writes"),
            orb_runtime::WriteStatus::Accepted
        );
        sandbox.close_stdin(id).expect("closes");
        let finished = finish(sandbox, id, Duration::from_secs(60));
        assert_eq!(finished.stdout.trim(), "got hello");
        assert_eq!(
            sandbox.write(id, b"late").expect("writes"),
            orb_runtime::WriteStatus::StdinClosed
        );
    });
}

/// A command that starts a child writing a counter to
/// `$NOURA_SCRATCH/beat` ten times a second, prints `started` and waits.
/// Process IDs inside bubblewrap's namespace mean nothing outside it, so
/// the tests watch the file instead.
fn heartbeat(ignore_sigterm: bool) -> Vec<String> {
    if cfg!(windows) {
        powershell(
            "$c = 'Import-Module Microsoft.PowerShell.Management, Microsoft.PowerShell.Utility; $i = 0; while ($true) { $i++; Set-Content -LiteralPath (Join-Path $env:NOURA_SCRATCH beat) -Value $i; Start-Sleep -Milliseconds 100 }'; \
             $b = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($c)); \
             Start-Process -NoNewWindow -FilePath powershell.exe -ArgumentList '-NoProfile','-EncodedCommand',$b; \
             [Console]::Out.WriteLine('started'); Start-Sleep -Seconds 300",
        )
    } else {
        let trap = if ignore_sigterm { "trap '' TERM; " } else { "" };
        shell(
            &format!(
                "{trap}( i=0; while :; do i=$((i+1)); echo $i > \"$NOURA_SCRATCH/beat\"; sleep 0.1; done ) & echo started; wait"
            ),
            "",
        )
    }
}

/// Waits until the heartbeat file changes, and returns its path.
fn wait_for_heartbeat(sandbox: &dyn Sandbox, id: orb_runtime::ProcessId) -> std::path::PathBuf {
    let response = sandbox
        .read(id, 0, usize::MAX, Duration::from_secs(30))
        .expect("reads");
    assert!(
        response.exit.is_none(),
        "the command ended early: {response:?}"
    );
    let app_scratch = scratch_of(sandbox);
    let beat = app_scratch.join("beat");
    let deadline = Instant::now() + Duration::from_secs(30);
    let first = loop {
        if let Ok(text) = std::fs::read_to_string(&beat)
            && !text.trim().is_empty()
        {
            break text;
        }
        assert!(
            Instant::now() < deadline,
            "the child never wrote {}",
            beat.display()
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    loop {
        let now = std::fs::read_to_string(&beat).unwrap_or_default();
        if !now.trim().is_empty() && now != first {
            return beat;
        }
        assert!(Instant::now() < deadline, "the heartbeat didn't move");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Fails when the heartbeat still moves a second after terminate.
fn assert_stopped(beat: &std::path::Path) {
    std::thread::sleep(Duration::from_millis(500));
    let before = std::fs::read_to_string(beat).unwrap_or_default();
    std::thread::sleep(Duration::from_millis(1500));
    let after = std::fs::read_to_string(beat).unwrap_or_default();
    assert_eq!(before, after, "a child survived terminate");
    let _ = std::fs::remove_file(beat);
}

fn scratch_of(sandbox: &dyn Sandbox) -> std::path::PathBuf {
    // Both modes run in the same run's folders; ask the command.
    let argv = shell("printf %s \"$NOURA_SCRATCH\"", "$env:NOURA_SCRATCH");
    let finished = support::run(sandbox, argv);
    std::path::PathBuf::from(finished.stdout.trim())
}
