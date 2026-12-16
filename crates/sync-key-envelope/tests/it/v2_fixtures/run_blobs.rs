//! `sync-v2-run-blobs.json`: run blob envelopes, Orb keys and route bodies
//! (§35).

use serde_json::json;
use sync_key_envelope::v2::{BlobEnvelopeHeader, wrap_blob_with_rng};
use sync_protocol::blob::encrypt_blob;
use sync_protocol::codec::{Bytes, Encode, List, Nested};
use sync_protocol::records::{
    BlobEnvelopeKind, BlobEnvelopesBody, BrowserStateBody, MAX_BLOB_RECIPIENTS, RunBlobInfoBody,
    Signed, orb_key,
};
use sync_protocol::types::{Digest, Id, SecretKey, to_hex};

use super::common::{Fixture, Shape, id, secret};
use super::world::{SeededRng, world};

pub fn fixture() -> Fixture {
    let w = world();
    let mut f = Fixture::new(
        "sync-v2-run-blobs.json",
        "Run blobs and browser state (sync-v2.md §35): the blob key envelope, its run-blob and browser-state kinds, the Orb key derivation, the creation and browser-state bodies, and malformed or tampered envelopes refused.",
    );
    f.actor(&w.alice_laptop);
    f.actor(&w.alice_phone);
    f.actor(&w.bob_laptop);

    let slots = [
        ("blob", id("run blob")),
        (
            "browser_state",
            orb_key(&w.workspace, "orb_01jd8x3k9q2m7v4c6b1n0p5r8t"),
        ),
    ];
    for (label, kind, slot) in [
        ("run_blob", BlobEnvelopeKind::RunBlob, slots[0].1),
        ("browser_state", BlobEnvelopeKind::BrowserState, slots[1].1),
    ] {
        let header = BlobEnvelopeHeader {
            workspace: w.workspace,
            kind,
            slot,
            wrapping_device: w.alice_laptop.device(),
        };
        let key = secret("blob key");
        let mut rng = SeededRng::new(label);
        let envelope = wrap_blob_with_rng(
            &header,
            &key,
            &w.alice_phone.card(),
            &w.alice_laptop.keys,
            &mut rng,
        )
        .expect("wraps");
        f.accept_signed(
            &format!("blob_envelope_{label}"),
            "blob_envelope",
            &envelope,
            &w.alice_laptop,
        );
        f.case(json!({
            "kind": "blob_envelope_unwrap",
            "name": format!("blob_envelope_{label}"),
            "envelope": to_hex(&envelope.to_bytes()),
            "recipient": "alice phone",
            "expect": to_hex(key.expose()),
        }));
        let mut wrong_kind = envelope.body.clone();
        wrong_kind.kind = if kind == BlobEnvelopeKind::RunBlob {
            BlobEnvelopeKind::BrowserState
        } else {
            BlobEnvelopeKind::RunBlob
        };
        let wrong = Signed::sign(wrong_kind, w.alice_laptop.keys.signing());
        f.case(json!({
            "kind": "blob_envelope_unwrap",
            "name": format!("blob_envelope_{label}_other_kind"),
            "envelope": to_hex(&wrong.to_bytes()),
            "recipient": "alice phone",
            "expect": "open",
        }));
    }

    // A malformed kind byte.
    let header = BlobEnvelopeHeader {
        workspace: w.workspace,
        kind: BlobEnvelopeKind::RunBlob,
        slot: slots[0].1,
        wrapping_device: w.alice_laptop.device(),
    };
    let mut rng = SeededRng::new("malformed");
    let envelope = wrap_blob_with_rng(
        &header,
        &secret("blob key"),
        &w.alice_phone.card(),
        &w.alice_laptop.keys,
        &mut rng,
    )
    .expect("wraps");
    let mut bytes = envelope.body.to_bytes();
    let kind_at = 3 + "noura.run.blob.envelope".len() + 16;
    bytes[kind_at] = 3;
    f.reject(
        "blob_envelope_kind_3",
        "blob_envelope",
        &bytes,
        json!({"decode": "unknown_value"}),
    );

    // Route bodies.
    let envelopes = List(vec![Nested(envelope.clone())]);
    f.accept(
        "blob_envelopes_body",
        "blob_envelopes_body",
        &BlobEnvelopesBody {
            envelopes: envelopes.clone(),
        },
        None,
        Shape::Body,
    );
    f.accept(
        "run_blob_info_body",
        "run_blob_info_body",
        &RunBlobInfoBody {
            length: 500,
            digest: Digest([0x44; 32]),
            envelopes: envelopes.clone(),
        },
        None,
        Shape::Body,
    );
    let blob = id("run blob");
    let key = secret("blob file key");
    let (ciphertext, blob_ref) =
        encrypt_blob(b"browser state for the fixture", blob, key).expect("encrypts");
    let body = BrowserStateBody {
        length: blob_ref.ciphertext_length,
        digest: blob_ref.ciphertext_digest,
        envelopes: envelopes.clone(),
        data: Bytes::new(ciphertext).expect("fits"),
    };
    f.accept(
        "browser_state_body",
        "browser_state_body",
        &body,
        None,
        Shape::Body,
    );
    // A digest that doesn't match the data is refused by the server.
    let mut bad = body.clone();
    bad.digest = Digest([0x5a; 32]);
    f.case(json!({
        "kind": "browser_state_consistent",
        "name": "browser_state_body_wrong_digest",
        "body": to_hex(&bad.to_bytes()),
        "expect": false,
    }));
    f.case(json!({
        "kind": "browser_state_consistent",
        "name": "browser_state_body_ok",
        "body": to_hex(&body.to_bytes()),
        "expect": true,
    }));

    f.case(json!({
        "kind": "orb_key",
        "name": "orb_key",
        "workspace": w.workspace.to_hex(),
        "orb_id": "orb_01jd8x3k9q2m7v4c6b1n0p5r8t",
        "expect": orb_key(&w.workspace, "orb_01jd8x3k9q2m7v4c6b1n0p5r8t").to_hex(),
    }));
    let _ = (
        MAX_BLOB_RECIPIENTS,
        SecretKey::random().map(|_| ()).ok(),
        Id::random().map(|_| ()).ok(),
    );
    f
}
