//! ADR 0011's policy and limits, on this computer's sandbox. On a computer
//! that `probe()` reports `Unavailable`, `support::sandbox` checks that CI
//! expected that before a test returns.

/// One case per rule of the policy table.
mod policy {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    use orb_runtime::{RunFolders, Sandbox};

    use crate::support::{self, powershell, run, shell};

    #[test]
    fn a_write_in_the_scratch_folder_lands() {
        let app_data = support::app_data();
        let Some(sandbox) = support::sandbox(support::policy(&app_data)) else {
            return;
        };
        let finished = run(
            &sandbox,
            shell(
                "echo hello > \"$NOURA_SCRATCH/out.txt\"",
                "Set-Content -LiteralPath (Join-Path $env:NOURA_SCRATCH out.txt) -Value hello",
            ),
        );
        assert!(finished.exit.success(), "{finished:?}");
        let written = app_data.path.join("runs/run-1/scratch/out.txt");
        assert_eq!(std::fs::read_to_string(written).unwrap().trim(), "hello");
    }

    #[test]
    fn a_write_outside_the_scratch_folder_fails() {
        let app_data = support::app_data();
        let Some(sandbox) = support::sandbox(support::policy(&app_data)) else {
            return;
        };
        let write = |target: &std::path::Path| {
            shell(
                &format!("echo escaped > '{}'", target.display()),
                &format!(
                    "Set-Content -LiteralPath '{}' -Value escaped",
                    target.display()
                ),
            )
        };
        // The same command works inside the scratch folder.
        let inside = sandbox.policy().folders().scratch().join("inside.txt");
        let control = run(&sandbox, write(&inside));
        assert!(control.exit.success(), "{control:?}");
        assert!(inside.is_file());

        let outside = tempfile::tempdir().unwrap();
        let target = support::real(outside.path()).join("escaped.txt");
        let finished = run(&sandbox, write(&target));
        assert!(!finished.exit.success(), "{finished:?}");
        assert!(
            !target.exists(),
            "the write landed outside the scratch folder"
        );
    }

    #[test]
    fn secrets_in_home_cant_be_read() {
        let app_data = support::app_data();
        let Some(sandbox) = support::sandbox(support::policy(&app_data)) else {
            return;
        };
        let planted = support::plant_in_home("secret");
        let mut files = vec![planted.0.clone()];
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(std::path::PathBuf::from)
            .unwrap();
        let ssh = home.join(".ssh").join("config");
        if ssh.is_file() {
            files.push(ssh);
        }
        assert_reads_work(&sandbox);
        for file in files {
            let finished = run(&sandbox, read_command(&file));
            assert!(
                !finished.exit.success(),
                "read {}: {finished:?}",
                file.display()
            );
            assert!(!finished.stdout.contains("secret"), "{finished:?}");
        }
    }

    #[test]
    fn the_app_data_and_other_runs_cant_be_read() {
        let app_data = support::app_data();
        let Some(sandbox) = support::sandbox(support::policy(&app_data)) else {
            return;
        };
        let other = RunFolders::create(&app_data.path, "run-2").unwrap();
        let other_file = other.scratch().join("notes.txt");
        std::fs::write(&other_file, "secret").unwrap();
        let settings = app_data.path.join("settings.json");
        std::fs::write(&settings, "secret").unwrap();
        assert_reads_work(&sandbox);
        for file in [other_file, settings] {
            let finished = run(&sandbox, read_command(&file));
            assert!(
                !finished.exit.success(),
                "read {}: {finished:?}",
                file.display()
            );
            assert!(!finished.stdout.contains("secret"), "{finished:?}");
        }
    }

    /// Noura from the Microsoft Store denies its package's whole folder,
    /// and each run's folders are inside it. Only Windows lets a grant
    /// inside a denied folder win.
    #[cfg(windows)]
    #[test]
    fn the_run_works_inside_a_denied_folder() {
        let app_data = support::app_data();
        let policy = support::policy(&app_data).with_denied(&app_data.path);
        let Some(sandbox) = support::sandbox(policy) else {
            return;
        };
        let settings = app_data.path.join("settings.json");
        std::fs::write(&settings, "secret").unwrap();
        assert_reads_work(&sandbox);
        let written = run(
            &sandbox,
            shell(
                "echo hello > \"$NOURA_SCRATCH/out.txt\"",
                "Set-Content -LiteralPath (Join-Path $env:NOURA_SCRATCH out.txt) -Value hello",
            ),
        );
        assert!(written.exit.success(), "{written:?}");
        let refused = run(&sandbox, read_command(&settings));
        assert!(!refused.exit.success(), "{refused:?}");
        assert!(!refused.stdout.contains("secret"), "{refused:?}");
    }

    #[test]
    fn git_runs_from_the_system() {
        let app_data = support::app_data();
        let Some(sandbox) = support::sandbox(support::policy(&app_data)) else {
            return;
        };
        let finished = run(&sandbox, vec!["git".into(), "--version".into()]);
        assert!(finished.exit.success(), "{finished:?}");
        assert!(finished.stdout.starts_with("git version"), "{finished:?}");
    }

    #[test]
    fn direct_network_fails() {
        let app_data = support::app_data();
        let Some(sandbox) = support::sandbox(support::policy(&app_data)) else {
            return;
        };
        let version = run(&sandbox, vec!["curl".into(), "--version".into()]);
        assert!(version.exit.success(), "{version:?}");
        let finished = run(&sandbox, curl("https://example.com/"));
        assert!(!finished.exit.success(), "{finished:?}");
        assert!(!finished.stdout.contains("Example Domain"), "{finished:?}");
    }

    #[test]
    fn outside_names_dont_resolve() {
        let app_data = support::app_data();
        let Some(sandbox) = support::sandbox(support::policy(&app_data)) else {
            return;
        };
        let argv = if cfg!(windows) {
            powershell("[System.Net.Dns]::GetHostAddresses('example.com')")
        } else if cfg!(target_os = "macos") {
            // ping resolves through mDNSResponder, as getaddrinfo does, and
            // says so when it can't.
            vec![
                "ping".into(),
                "-c".into(),
                "1".into(),
                "-t".into(),
                "2".into(),
                "example.com".into(),
            ]
        } else {
            vec!["getent".into(), "ahosts".into(), "example.com".into()]
        };
        let finished = run(&sandbox, argv);
        assert!(!finished.exit.success(), "{finished:?}");
        if cfg!(windows) {
            assert!(finished.stderr.contains("GetHostAddresses"), "{finished:?}");
        } else if cfg!(target_os = "macos") {
            assert!(finished.stderr.contains("cannot resolve"), "{finished:?}");
        } else if cfg!(target_os = "linux") {
            assert_eq!(finished.exit.code, Some(2), "{finished:?}");
        }
    }

    /// The one way out: the loopback port of the command's own egress
    /// proxy pass (ticket 21). A stand-in proxy answers there; the URL the
    /// command gets carries no credential.
    #[test]
    fn the_proxy_port_is_reachable() {
        let app_data = support::app_data();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let Some(sandbox) = support::sandbox(support::policy(&app_data)) else {
            return;
        };
        let proxy = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(30)))
                .unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 1024];
            while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                let n = stream.read(&mut buffer).unwrap();
                assert!(n > 0, "the request ended early");
                request.extend_from_slice(&buffer[..n]);
            }
            stream
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\nproxied\n",
                )
                .unwrap();
            String::from_utf8_lossy(&request).into_owned()
        });
        let id = sandbox
            .start(orb_runtime::StartRequest {
                argv: curl("http://example.com/"),
                proxy: Some(address),
                ..orb_runtime::StartRequest::default()
            })
            .unwrap();
        let finished = support::finish(&sandbox, id, Duration::from_secs(120));
        assert!(finished.exit.success(), "{finished:?}");
        assert_eq!(finished.stdout.trim(), "proxied");
        let request = proxy.join().unwrap();
        assert!(
            request.starts_with("GET http://example.com/ HTTP/1.1"),
            "{request}"
        );
        assert!(!request.contains("Proxy-Authorization"), "{request}");
    }

    /// A command's own proxy must be on loopback too.
    #[test]
    fn a_proxy_off_loopback_is_refused() {
        let app_data = support::app_data();
        let sandbox = orb_runtime::full_access(support::policy(&app_data));
        let started = sandbox.start(orb_runtime::StartRequest {
            argv: curl("http://example.com/"),
            proxy: Some("10.0.0.1:8080".parse().unwrap()),
            ..orb_runtime::StartRequest::default()
        });
        assert!(matches!(
            started,
            Err(orb_runtime::RuntimeError::ProxyNotLoopback)
        ));
    }

    /// The read command works on a file in the scratch folder, so a failed
    /// read elsewhere means a denial.
    fn assert_reads_work(sandbox: &orb_runtime::Executor) {
        let file = sandbox.policy().folders().scratch().join("readable.txt");
        std::fs::write(&file, "readable").unwrap();
        let finished = run(sandbox, read_command(&file));
        assert!(finished.exit.success(), "{finished:?}");
        assert_eq!(finished.stdout.trim(), "readable");
    }

    fn read_command(file: &std::path::Path) -> Vec<String> {
        if cfg!(windows) {
            powershell(&format!("Get-Content -LiteralPath '{}'", file.display()))
        } else {
            vec!["cat".into(), file.display().to_string()]
        }
    }

    fn curl(url: &str) -> Vec<String> {
        ["curl", "-sS", "--max-time", "20", url]
            .map(String::from)
            .to_vec()
    }
}

/// Time and memory stay bounded.
mod limits {
    use std::time::{Duration, Instant};

    use orb_runtime::{Limits, Sandbox, StartRequest};

    use crate::support::{self, finish, powershell, shell};

    #[test]
    fn an_endless_loop_ends_at_the_time_limit() {
        let app_data = support::app_data();
        let limits = Limits {
            time: Duration::from_secs(2),
            ..Limits::default()
        };
        let policy = support::policy(&app_data).with_limits(limits);
        let full = orb_runtime::full_access(policy.clone());
        check_time_limit(&full);
        if let Some(sandbox) = support::sandbox(policy) {
            check_time_limit(&sandbox);
        }
    }

    fn check_time_limit(sandbox: &dyn Sandbox) {
        let argv = shell("while :; do :; done", "while ($true) { }");
        let started = Instant::now();
        let id = sandbox.start(StartRequest::new(argv)).unwrap();
        let exit = finish(sandbox, id, Duration::from_secs(30)).exit;
        assert!(exit.timed_out, "{exit:?}");
        let took = started.elapsed();
        assert!(took >= Duration::from_secs(2), "ended after {took:?}");
        assert!(took < Duration::from_secs(10), "ended after {took:?}");
    }

    /// The default limit is 10 minutes.
    #[test]
    fn the_default_time_limit_is_ten_minutes() {
        assert_eq!(Limits::default().time, Duration::from_secs(600));
        let app_data = support::app_data();
        assert_eq!(
            support::policy(&app_data).limits().time,
            Duration::from_secs(600)
        );
    }

    /// An allocation past the cap fails where the platform has one: Linux
    /// counts address space, Windows the job's committed memory. macOS has
    /// no cap to enforce.
    #[test]
    fn an_allocation_past_the_cap_fails() {
        if cfg!(target_os = "macos") {
            return;
        }
        let app_data = support::app_data();
        let capped = support::policy(&app_data).with_limits(Limits {
            memory: Some(512 << 20),
            ..Limits::default()
        });
        let uncapped = support::policy(&app_data).with_limits(Limits {
            memory: None,
            ..Limits::default()
        });
        check_memory_cap(
            &orb_runtime::full_access(capped.clone()),
            &orb_runtime::full_access(uncapped.clone()),
        );
        if let (Some(capped), Some(uncapped)) =
            (support::sandbox(capped), support::sandbox(uncapped))
        {
            check_memory_cap(&capped, &uncapped);
        }
    }

    fn check_memory_cap(capped: &dyn Sandbox, uncapped: &dyn Sandbox) {
        // Allocates and touches 1 GiB.
        let argv = if cfg!(windows) {
            powershell(
                "$b = [byte[]]::new(1GB); for ($i = 0; $i -lt $b.Length; $i += 4096) { $b[$i] = 1 }; 'done'",
            )
        } else {
            shell("python3 -c 'b = bytearray(1 << 30); print(\"done\")'", "")
        };
        let without = support::run(uncapped, argv.clone());
        assert!(without.exit.success(), "without a cap: {without:?}");
        let with = support::run(capped, argv);
        assert!(!with.exit.success(), "with a cap: {with:?}");
        assert!(!with.stdout.contains("done"), "{with:?}");
    }
}
