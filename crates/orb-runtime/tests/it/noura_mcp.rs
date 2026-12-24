//! `noura-mcp` in the shell a command gets, against a stand-in for Noura's
//! bridge: every word arrives unchanged, and a call that fails never looks
//! like one that worked. Each test runs under Full access, and in the
//! sandbox too where this computer has one.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use orb_runtime::{NouraMcp, Sandbox, StartRequest};

use crate::support::{self, Finished};

const SECRET: &str = "5ecret0f0ne0command";

/// A bridge that sends the words of each request to the test. Its answer
/// goes by the first word: `no` and `bad` are refusals, `cut` stops halfway
/// and `gone` never answers.
fn bridge() -> (SocketAddr, Receiver<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let (send, words) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = Vec::new();
            let mut chunk = [0; 4096];
            let (head, body) = loop {
                let text = String::from_utf8_lossy(&request).into_owned();
                if let Some((head, _)) = text.split_once("\r\n\r\n") {
                    let length: usize = head
                        .lines()
                        .find_map(|line| line.strip_prefix("Content-Length: "))
                        .unwrap()
                        .parse()
                        .unwrap();
                    let body = head.len() + 4;
                    if request.len() == body + length {
                        break (head.to_owned(), request.split_off(body));
                    }
                }
                match stream.read(&mut chunk) {
                    Ok(read) if read > 0 => request.extend_from_slice(&chunk[..read]),
                    _ => break (text, Vec::new()),
                }
            };
            // The egress proxy refuses a request that gives only a path.
            let asked = head.split(' ').nth(1).unwrap_or_default();
            assert!(
                asked.starts_with("http://") && asked.contains(&format!("/{SECRET}/cli")),
                "{head}"
            );
            let body = String::from_utf8(body).unwrap();
            let words: Vec<String> = body.split_terminator('\0').map(str::to_owned).collect();
            let (status, length) = match words.first().map(String::as_str) {
                Some("no") => (502, 10),
                Some("bad") => (400, 10),
                Some("cut") => (200, 900),
                _ => (200, 10),
            };
            if words.first().is_none_or(|word| word != "gone") {
                let answer = format!(
                    "HTTP/1.1 {status} Any\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n\r\n{{\"is\":{}1}}",
                    if length == 10 { "11" } else { "1" }
                );
                stream.write_all(answer.as_bytes()).unwrap();
            }
            if send.send(words).is_err() {
                return;
            }
        }
    });
    (address, words)
}

/// Full access, which reaches the bridge itself, then the sandbox when there
/// is one, which reaches it through the command's proxy.
fn each_mode(test: impl Fn(&dyn Fn(&str) -> Finished, &Receiver<Vec<String>>)) {
    each_mode_with(|_| {}, test);
}

/// [`each_mode`], with the programs that `prepare` puts in a folder first
/// on the `PATH`.
fn each_mode_with(
    prepare: impl Fn(&Path),
    test: impl Fn(&dyn Fn(&str) -> Finished, &Receiver<Vec<String>>),
) {
    for sandboxed in [false, true] {
        let app_data = support::app_data();
        let policy = support::policy(&app_data);
        let staged = NouraMcp::stage(policy.folders().scratch()).unwrap();
        let bin = policy.folders().scratch().join("bin");
        std::fs::create_dir(&bin).unwrap();
        prepare(&bin);
        let policy = policy.with_path_entry(&bin);
        let policy = match staged.folder() {
            Some(folder) => policy.with_path_entry(folder),
            None => policy,
        };
        let sandbox = if sandboxed {
            let Some(sandbox) = support::sandbox(policy) else {
                return;
            };
            sandbox
        } else {
            orb_runtime::full_access(policy)
        };
        let (address, words) = bridge();
        let (url, proxy) = if sandboxed {
            (format!("http://noura-mcp.local/{SECRET}"), Some(address))
        } else {
            (format!("http://{address}/{SECRET}"), None)
        };
        let run = |command: &str| {
            let mut request = StartRequest::new(orb_runtime::shell(command, false, true));
            request.env = vec![
                // As a company's policy may have it: no script file runs.
                (
                    "PSExecutionPolicyPreference".to_owned(),
                    "AllSigned".to_owned(),
                ),
                ("NOURA_MCP_URL".to_owned(), url.clone()),
                ("HTTP_PROXY".to_owned(), format!("http://{address}")),
            ];
            request.proxy = proxy;
            let id = sandbox.start(request).unwrap();
            support::finish(&sandbox, id, Duration::from_secs(120))
        };
        test(&run, &words);
        let folder = staged.folder().map(Path::to_owned);
        drop(staged);
        assert!(folder.is_none_or(|folder| !folder.exists()));
    }
}

/// `text` as one quoted word of the command's shell.
fn quoted(text: &str) -> String {
    let quote = if cfg!(windows) { "''" } else { r"'\''" };
    format!("'{}'", text.replace('\'', quote))
}

#[test]
fn every_word_arrives_as_written() {
    let hard = [
        r#"{"title":"Say \"hi\"","path":"C:\\Notes\\","empty":""}"#,
        "{\"text\":\"l'été à Québec, ☃ 🎉\"}",
        "{\n  \"two\":  \"lines and   spaces\",\n\t\"tab\": \"%PATH% $HOME `x` !! & | > * ~\"\n}",
        "{}",
        "",
        "ends with a backslash \\",
        "ends with a quote \"",
    ];
    each_mode(|run, words| {
        for text in hard {
            let finished = run(&format!("noura-mcp call plugins a__b {}", quoted(text)));
            assert!(finished.exit.success(), "{text}: {finished:?}");
            assert_eq!(finished.stdout.trim(), "{\"is\":111}", "{finished:?}");
            assert_eq!(words.recv().unwrap(), ["call", "plugins", "a__b", text]);
        }

        // The form for text too long or too full of quotes for a word.
        let text = "{\"text\":\"l'été, \\\"it's\\\" $HOME\",\n \"more\": 'x'}";
        let piped = if cfg!(windows) {
            format!("@'\n{text}\n'@ | noura-mcp call plugins a__b -")
        } else {
            format!("noura-mcp call plugins a__b - <<'END'\n{text}\nEND")
        };
        let finished = run(&piped);
        assert!(finished.exit.success(), "{finished:?}");
        let got = words.recv().unwrap();
        assert_eq!(got[..3], ["call", "plugins", "a__b"]);
        assert_eq!(got[3].trim_end(), text);

        // Words that look like options are words.
        run("noura-mcp -h");
        assert_eq!(words.recv().unwrap(), ["-h"]);
        run("noura-mcp search -5 x:y");
        assert_eq!(words.recv().unwrap(), ["search", "-5", "x:y"]);
        run("noura-mcp");
        assert!(words.recv().unwrap().is_empty());
    });
}

#[test]
fn a_failed_call_never_looks_like_a_success() {
    each_mode(|run, words| {
        for (word, code, said) in [
            ("no", 1, "{\"is\":111}"),
            ("bad", 2, "{\"is\":111}"),
            ("cut", 1, "didn't arrive whole"),
            ("gone", 1, "didn't arrive whole"),
        ] {
            let finished = run(&format!("noura-mcp {word}"));
            assert_eq!(finished.exit.code, Some(code), "{word}: {finished:?}");
            assert!(finished.stderr.contains(said), "{word}: {finished:?}");
            assert_eq!(finished.stdout, "", "{word}: {finished:?}");
            assert_eq!(words.recv().unwrap(), [word]);
        }

        // The shell sees it too.
        let checked = if cfg!(windows) {
            "noura-mcp no; if ($?) { 'worked' } else { \"failed $LASTEXITCODE\" }; exit 0"
        } else {
            "if noura-mcp no; then echo worked; else echo failed $?; fi"
        };
        assert_eq!(run(checked).stdout.trim(), "failed 1");

        let nobody = if cfg!(windows) {
            [
                "$env:NOURA_MCP_URL = ''; noura-mcp servers",
                "$env:NOURA_MCP_URL = 'http://127.0.0.1:1/x'; noura-mcp servers",
            ]
        } else {
            [
                "NOURA_MCP_URL= noura-mcp servers",
                "NOURA_MCP_URL=http://127.0.0.1:1/x noura-mcp servers",
            ]
        };
        for (command, said) in nobody
            .iter()
            .zip(["aren't available", "Couldn't reach Noura"])
        {
            let finished = run(command);
            assert_eq!(finished.exit.code, Some(1), "{finished:?}");
            assert!(finished.stderr.contains(said), "{finished:?}");
        }
    });
}

/// Under a policy that lets no script file run, `noura-mcp` still works,
/// and a script file that the policy stops says so.
#[test]
#[cfg(windows)]
fn a_policy_against_script_files_stops_only_those() {
    each_mode(|run, words| {
        let finished = run("noura-mcp servers");
        assert!(finished.exit.success(), "{finished:?}");
        assert_eq!(finished.stderr, "", "{finished:?}");
        assert_eq!(words.recv().unwrap(), ["servers"]);

        let finished = run("Set-Content \"$env:NOURA_SCRATCH\\mine.ps1\" \"'ran'\"; \
             & \"$env:NOURA_SCRATCH\\mine.ps1\"");
        assert_eq!(finished.exit.code, Some(1), "{finished:?}");
        assert!(!finished.stdout.contains("ran"), "{finished:?}");
        // PowerShell breaks a long line anywhere.
        let said: String = finished.stderr.split_whitespace().collect();
        assert!(said.contains("mine.ps1"), "{finished:?}");
    });
}

/// Where a policy limits PowerShell's language too, the call can't be made,
/// and says so.
#[test]
#[cfg(windows)]
fn a_policy_against_the_language_gives_a_clear_error() {
    each_mode(|run, words| {
        // The mode holds for text that PowerShell reads after the change.
        let finished = run(
            "$text = \"function limited {\" + ${function:noura-mcp} + \"}\"; \
             $ExecutionContext.SessionState.LanguageMode = 'ConstrainedLanguage'; \
             Invoke-Expression $text; limited servers",
        );
        assert_eq!(finished.exit.code, Some(1), "{finished:?}");
        let said = finished
            .stderr
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(said.contains("Nothing was called."), "{finished:?}");
        assert!(words.try_recv().is_err());
    });
}

/// `npm` and `npx` run no script file, and `cmd` never reads an argument.
/// This computer's Node runs a stand-in for npm that prints what it got.
#[test]
#[cfg(windows)]
fn npm_gets_each_argument_whole_and_starts_nothing_else() {
    let path = std::env::var_os("PATH").unwrap();
    let node = std::env::split_paths(&path)
        .map(|folder| folder.join("node.exe"))
        .find(|node| node.is_file());
    let Some(node) = node else {
        assert!(std::env::var_os("CI").is_none(), "CI has Node");
        eprintln!("skipped: this computer has no Node");
        return;
    };
    let with_npm = |bin: &Path| {
        std::fs::copy(&node, bin.join("node.exe")).unwrap();
        let programs = bin.join("node_modules/npm/bin");
        std::fs::create_dir_all(&programs).unwrap();
        // ASCII, since PowerShell prints in the console's code page.
        let source = "const got = JSON.stringify(process.argv.slice(1)); \
             console.log(got.replace(/[^\\x00-\\x7f]/g, (unit) => \
             '\\\\u' + unit.charCodeAt(0).toString(16).padStart(4, '0'))); \
             process.exit(3);";
        for program in ["npm", "npx"] {
            std::fs::write(programs.join(format!("{program}-cli.js")), source).unwrap();
            // What PowerShell and `cmd` would start by name.
            for other in ["ps1", "cmd"] {
                let file = bin.join(format!("{program}.{other}"));
                std::fs::write(file, "echo wrong\r\n").unwrap();
            }
        }
    };
    each_mode_with(with_npm, |run, _| {
        for program in ["npm", "npx"] {
            let words = [
                "run",
                "a&echo injected",
                "a & echo injected",
                "%PATH%",
                "^|<>()!",
                "\" & echo injected & \"",
                r#"{"a":"it's \"b\"","c":"d\\"}"#,
                r#"C:\one\" two \\"three four"#,
                "ends with \\",
                "",
                "l'été ☃",
                "--flag=x y",
            ];
            let quoted: Vec<String> = words.iter().map(|word| quoted(word)).collect();
            let finished = run(&format!("{program} {}", quoted.join(" ")));
            assert_eq!(finished.exit.code, Some(3), "{finished:?}");
            assert_eq!(finished.stderr, "", "{finished:?}");
            let got: Vec<String> = serde_json::from_str(finished.stdout.trim()).unwrap();
            assert!(got[0].ends_with(&format!("{program}-cli.js")), "{got:?}");
            assert_eq!(got[1..], words);
        }
    });
    // Without Node, the command says so and fails.
    let without = |bin: &Path| std::fs::write(bin.join("node.exe"), "").unwrap();
    each_mode_with(without, |run, _| {
        let finished = run("npm install");
        assert_eq!(finished.exit.code, Some(1), "{finished:?}");
        let said = finished
            .stderr
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        assert!(said.contains("so nothing ran"), "{finished:?}");
    });
}

/// The address holds the bridge's secret, so no process may show it.
#[test]
#[cfg(unix)]
fn the_process_list_never_shows_the_secret() {
    let app_data = support::app_data();
    let policy = support::policy(&app_data);
    let staged = NouraMcp::stage(policy.folders().scratch()).unwrap();
    let sandbox = orb_runtime::full_access(policy.with_path_entry(staged.folder().unwrap()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let mut request = StartRequest::new(orb_runtime::shell("noura-mcp servers", false, true));
    request.env = vec![(
        "NOURA_MCP_URL".to_owned(),
        format!("http://{address}/{SECRET}"),
    )];
    let id = sandbox.start(request).unwrap();
    let (stream, _) = listener.accept().unwrap();
    let shown = std::process::Command::new("ps")
        .args(["-A", "-ww", "-o", "args="])
        .output()
        .unwrap();
    let shown = String::from_utf8_lossy(&shown.stdout).into_owned();
    drop(stream);
    support::finish(&sandbox, id, Duration::from_secs(60));
    assert!(shown.contains("noura-mcp servers"), "{shown}");
    assert!(!shown.contains(SECRET), "{shown}");
}
