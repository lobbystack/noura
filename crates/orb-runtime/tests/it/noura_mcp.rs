//! `noura-mcp` in the shell a command gets, against a stand-in for Noura's
//! bridge: every word arrives unchanged, and a call that fails never looks
//! like one that worked. Each test runs under Full access, and in the
//! sandbox too where this computer has one.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener};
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
            assert!(head.starts_with(&format!("POST /{SECRET}/cli")), "{head}");
            let body = String::from_utf8(body).unwrap();
            let words: Vec<String> = body.split_terminator('\0').map(str::to_owned).collect();
            let (status, length) = match words.first().map(String::as_str) {
                Some("no") => (502, 9),
                Some("bad") => (400, 9),
                Some("cut") => (200, 900),
                _ => (200, 9),
            };
            if words.first().is_none_or(|word| word != "gone") {
                let answer = format!(
                    "HTTP/1.1 {status} Any\r\nContent-Type: application/json\r\nContent-Length: {length}\r\n\r\n{{\"is\":{}1}}",
                    if length == 9 { "11" } else { "1" }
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
    for sandboxed in [false, true] {
        let app_data = support::app_data();
        let policy = support::policy(&app_data);
        let staged = NouraMcp::stage(policy.folders().scratch()).unwrap();
        let policy = policy.with_path_entry(staged.folder());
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
            let mut request = StartRequest::new(orb_runtime::shell(command, false));
            request.env = vec![
                ("NOURA_MCP_URL".to_owned(), url.clone()),
                ("HTTP_PROXY".to_owned(), format!("http://{address}")),
            ];
            request.proxy = proxy;
            let id = sandbox.start(request).unwrap();
            support::finish(&sandbox, id, Duration::from_secs(120))
        };
        test(&run, &words);
        let folder = staged.folder().to_owned();
        drop(staged);
        assert!(!folder.exists(), "it goes with its command");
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

/// Windows runs no script file by default, and `npm` and `npx` are ones too.
#[test]
#[cfg(windows)]
fn a_command_runs_script_files_by_name() {
    let app_data = support::app_data();
    let policy = support::policy(&app_data);
    let bin = policy.folders().scratch().join("bin");
    std::fs::create_dir(&bin).unwrap();
    std::fs::write(bin.join("npx.ps1"), "\"ran $args\"\nexit 3\n").unwrap();
    std::fs::write(bin.join("npx.cmd"), "@exit /b 9\n").unwrap();
    let sandbox = orb_runtime::full_access(policy.with_path_entry(&bin));
    let command = "Get-ExecutionPolicy; npx one";
    let request = StartRequest::new(orb_runtime::shell(command, false));
    let id = sandbox.start(request).unwrap();
    let finished = support::finish(&sandbox, id, Duration::from_secs(120));
    assert!(finished.stdout.contains("Bypass"), "{finished:?}");
    assert!(finished.stdout.contains("ran one"), "{finished:?}");
    assert_eq!(finished.exit.code, Some(3), "{finished:?}");
}

/// The address holds the bridge's secret, so no process may show it.
#[test]
#[cfg(unix)]
fn the_process_list_never_shows_the_secret() {
    let app_data = support::app_data();
    let policy = support::policy(&app_data);
    let staged = NouraMcp::stage(policy.folders().scratch()).unwrap();
    let sandbox = orb_runtime::full_access(policy.with_path_entry(staged.folder()));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let mut request = StartRequest::new(orb_runtime::shell("noura-mcp servers", false));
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
