//! The toolchain manifest's signature and its version rule, with test
//! keys.

use orb_runtime::toolchains::manifest::{self, ManifestError};
use orb_runtime::toolchains::{Refresh, ToolchainClient, ToolchainError};

use crate::fixtures::{self, FakeClock, Keys, Server};

/// The signed manifest verifies under its key, and fails with any byte
/// changed, under another key, with a field this build doesn't know, or
/// with its signature changed.
#[test]
fn signature() {
    let server = Server::start();
    let keys = Keys::new();
    let manifest = fixtures::manifest(&server, 1, "a");
    let bytes = serde_json::to_vec(&manifest).unwrap();
    let signature = keys.sign(&bytes);
    let options = manifest::VerifyOptions {
        allow_loopback_http: true,
    };
    let verified = manifest::verify_with(&bytes, &signature, &keys.public(), options).unwrap();
    assert_eq!(verified, manifest);

    // Every byte, changed in turn.
    for index in 0..bytes.len() {
        let mut changed = bytes.clone();
        changed[index] ^= 0x01;
        assert!(
            manifest::verify_with(&changed, &signature, &keys.public(), options).is_err(),
            "a change at byte {index} verified"
        );
    }

    // Another key's signature, and the right signature under another key.
    let other = Keys::new();
    assert_eq!(
        manifest::verify_with(&bytes, &other.sign(&bytes), &keys.public(), options),
        Err(ManifestError::BadSignature)
    );
    assert_eq!(
        manifest::verify_with(&bytes, &signature, &other.public(), options),
        Err(ManifestError::BadSignature)
    );

    // A field this build doesn't know, signed by the right key.
    let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    value["mirror"] = serde_json::json!("https://example.com/");
    let unknown = serde_json::to_vec(&value).unwrap();
    assert!(matches!(
        manifest::verify_with(&unknown, &keys.sign(&unknown), &keys.public(), options),
        Err(ManifestError::Parse(_))
    ));
    let mut value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let platform = fixtures::platform().name();
    value["platforms"][platform]["python"]["parts"][0]["sha512"] = serde_json::json!("00");
    let nested = serde_json::to_vec(&value).unwrap();
    assert!(matches!(
        manifest::verify_with(&nested, &keys.sign(&nested), &keys.public(), options),
        Err(ManifestError::Parse(_))
    ));

    // A changed signature.
    let mut lines: Vec<String> = signature.lines().map(str::to_owned).collect();
    let mut sig: Vec<u8> = lines[1].bytes().collect();
    sig[10] = if sig[10] == b'A' { b'B' } else { b'A' };
    lines[1] = String::from_utf8(sig).unwrap();
    assert!(manifest::verify_with(&bytes, &lines.join("\n"), &keys.public(), options).is_err());

    // A shipped build accepts only https:// downloads.
    assert!(matches!(
        manifest::verify(&bytes, &signature, &keys.public()),
        Err(ManifestError::Invalid(_))
    ));
}

/// A client never takes a manifest older than the one it holds, nor the
/// same version with other contents, and keeps the newest across
/// restarts.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_rollback() {
    let server = Server::start();
    let keys = Keys::new();
    let clock = FakeClock::new();
    let app_data = fixtures::app_data();
    let client = ToolchainClient::open(app_data.path(), server.options(&keys, &clock)).unwrap();

    server.publish(&fixtures::manifest(&server, 2, "v2"), &keys);
    assert_eq!(
        client.refresh().await.unwrap(),
        Refresh::Updated { version: 2 }
    );
    assert_eq!(
        client.refresh().await.unwrap(),
        Refresh::Unchanged { version: 2 }
    );

    // An older version, validly signed.
    server.publish(&fixtures::manifest(&server, 1, "v1"), &keys);
    let refused = client.refresh().await.unwrap_err();
    assert!(
        matches!(
            refused,
            ToolchainError::Manifest(ManifestError::Rollback {
                offered: 1,
                held: 2
            })
        ),
        "{refused:?}"
    );
    assert_eq!(client.manifest().unwrap().version, 2);

    // The same version with other contents.
    server.publish(&fixtures::manifest(&server, 2, "other"), &keys);
    assert!(matches!(
        client.refresh().await.unwrap_err(),
        ToolchainError::Manifest(ManifestError::ChangedVersion(2))
    ));

    // A newer one replaces it, and survives a restart, where the older
    // one is refused again.
    server.publish(&fixtures::manifest(&server, 3, "v3"), &keys);
    assert_eq!(
        client.refresh().await.unwrap(),
        Refresh::Updated { version: 3 }
    );
    drop(client);
    let reopened = ToolchainClient::open(app_data.path(), server.options(&keys, &clock)).unwrap();
    assert_eq!(reopened.manifest().unwrap().version, 3);
    server.publish(&fixtures::manifest(&server, 2, "v2"), &keys);
    assert!(reopened.refresh().await.is_err());
    assert_eq!(reopened.manifest().unwrap().version, 3);

    // A held manifest that no longer verifies, as after tampering on
    // disk, is ignored.
    let held = app_data.path().join("toolchains").join("manifest.json");
    let mut bytes = std::fs::read(&held).unwrap();
    let last = bytes.len() - 2;
    bytes[last] ^= 0x01;
    std::fs::write(&held, bytes).unwrap();
    let tampered = ToolchainClient::open(app_data.path(), server.options(&keys, &clock)).unwrap();
    assert!(tampered.manifest().is_none());
}

/// A build without a manifest key verifies nothing.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_build_without_a_key_takes_no_manifest() {
    let server = Server::start();
    let keys = Keys::new();
    let clock = FakeClock::new();
    server.publish(&fixtures::manifest(&server, 1, "a"), &keys);
    let app_data = fixtures::app_data();
    let mut options = server.options(&keys, &clock);
    options.public_key = None;
    let client = ToolchainClient::open(app_data.path(), options).unwrap();
    assert!(matches!(client.refresh().await, Err(ToolchainError::NoKey)));
}
