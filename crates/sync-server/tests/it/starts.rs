//! `sync-server version` reports the native libraries the binary links:
//! the SQLite that sqlx bundles and the vendored OpenSSL. `serve` says at
//! start when nobody can sign up.

use crate::support;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};

#[test]
fn version_reports_the_linked_libraries() {
    let output = Command::new(env!("CARGO_BIN_EXE_sync-server"))
        .arg("version")
        .output()
        .expect("binary runs");

    assert!(output.status.success(), "exit status {}", output.status);
    let stdout = String::from_utf8(output.stdout).expect("UTF-8 output");
    assert!(stdout.starts_with("sync-server "), "{stdout}");
    assert!(stdout.contains("SQLite 3."), "{stdout}");
    assert!(stdout.contains("OpenSSL 3."), "{stdout}");
}

/// A release deploy trusts this answer to say which build is live.
#[tokio::test]
async fn version_is_public_and_names_the_commit_of_the_image() {
    let dir = tempfile::tempdir().expect("temporary directory");
    let data = dir.path().join("data");
    assert!(support::run(&["migrate"], &data).status.success());
    for (set, commit) in [
        ("0123abcd", serde_json::json!("0123abcd")),
        ("", serde_json::Value::Null),
    ] {
        let mut command = Command::new(support::BIN);
        command.arg("serve").arg("--data").arg(&data);
        command.env("NOURA_COMMIT", set);
        let server = support::Server::start_with(&mut command);
        let reply = support::Client::new(server.base(), None)
            .get("/version")
            .await;
        assert_eq!(reply.status, 200);
        assert_eq!(reply.headers["cache-control"], "no-store");
        let body: serde_json::Value = serde_json::from_slice(&reply.body).expect("JSON");
        assert_eq!(
            body,
            serde_json::json!({ "version": env!("CARGO_PKG_VERSION"), "commit": commit })
        );
    }
}

#[test]
fn an_unknown_command_prints_the_usage() {
    let output = Command::new(env!("CARGO_BIN_EXE_sync-server"))
        .arg("launch")
        .output()
        .expect("binary runs");
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8(output.stderr).expect("UTF-8 output");
    assert!(stderr.contains("usage: sync-server"), "{stderr}");
}

/// What `serve` prints before it says it listens, with `vars` set and the
/// mail and allowlist variables otherwise unset.
fn startup_lines(vars: &[(&str, &str)]) -> Vec<String> {
    let dir = tempfile::tempdir().expect("temporary directory");
    let data = dir.path().join("data");
    assert!(support::run(&["migrate"], &data).status.success());
    let mut command = Command::new(support::BIN);
    command
        .args(["serve", "--listen", "127.0.0.1:0", "--data"])
        .arg(&data);
    for name in [
        "NOURA_ALLOWED_EMAILS",
        "NOURA_SMTP_URL",
        "NOURA_RESEND_API_KEY",
        "NOURA_RESEND_ENDPOINT",
    ] {
        command.env_remove(name);
    }
    let mut child = command
        .envs(vars.iter().copied())
        .stderr(Stdio::piped())
        .spawn()
        .expect("serve starts");
    let stderr = child.stderr.take().expect("stderr");
    let mut before = Vec::new();
    for line in BufReader::new(stderr).lines() {
        let line = line.expect("a line");
        if line.starts_with("sync-server listening on") {
            break;
        }
        before.push(line);
    }
    let _ = child.kill();
    let _ = child.wait();
    before
}

#[test]
fn serve_says_when_nobody_can_sign_up() {
    let lines = startup_lines(&[]);
    let said = |text: &str| lines.iter().any(|line| line.contains(text));
    assert!(said("sync-server: no mail transport"), "{lines:?}");
    assert!(
        said("sync-server: NOURA_ALLOWED_EMAILS is empty"),
        "{lines:?}"
    );

    let lines = startup_lines(&[
        ("NOURA_ALLOWED_EMAILS", "ana@example.com"),
        ("NOURA_SMTP_URL", "smtp://127.0.0.1:2525"),
    ]);
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("mail transport") || line.contains("NOURA_ALLOWED_EMAILS")),
        "{lines:?}"
    );
}
