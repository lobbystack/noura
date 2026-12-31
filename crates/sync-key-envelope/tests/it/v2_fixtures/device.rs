//! `sync-v2-device.json`: the device card with an X-Wing key, its
//! fingerprint, and the enrollment proof (§7).

use serde_json::json;
use sync_key_envelope::v2::enroll;
use sync_protocol::codec::Encode;
use sync_protocol::records::fingerprint_text;
use sync_protocol::types::{Id, Key, to_hex};

use super::common::{Actor, Fixture, Shape};

pub const ORIGIN: &str = "https://sync.noura.app";
pub const CHALLENGE: Key = Key([0x42; 32]);

pub fn fixture() -> Fixture {
    let mut f = Fixture::new(
        "sync-v2-device.json",
        "Devices (sync-v2.md §7): a card with a real X-Wing public key and its fingerprint, and the enrollment proof that the server's verifier accepts, refusing a proof for another origin, account, key or challenge.",
    );
    // The example of §32, whose X-Wing key bytes are filler: a card's
    // encoding doesn't check them.
    let example =
        sync_protocol::records::Card::new(Id([0x11; 16]), Key([0x33; 32]), vec![0x44; 1_216])
            .unwrap();
    f.accept(
        "card_example_section_32",
        "card",
        &example,
        None,
        Shape::Tagged,
    );
    let laptop = Actor::new("ida", "ida laptop");
    f.actor(&laptop);
    let card = laptop.card();
    f.accept(
        "card_with_an_x_wing_key",
        "card",
        &card,
        None,
        Shape::Tagged,
    );
    f.case(json!({
        "kind": "fingerprint",
        "name": "fingerprint_of_the_card",
        "card": to_hex(&card.to_bytes()),
        "expect": card.fingerprint().to_hex(),
        "text": fingerprint_text(&card.fingerprint()),
    }));
    f.case(json!({
        "kind": "hpke_card",
        "name": "the_card_carries_the_x_wing_key_of_its_seed",
        "actor": "ida laptop",
        "card": to_hex(&card.to_bytes()),
        "expect": true,
    }));
    let proof = enroll(&laptop.keys, laptop.account, ORIGIN, CHALLENGE);
    f.accept_signed("enroll", "enroll", &proof, &laptop);
    let context =
        |name: &str, proof: Vec<u8>, origin: &str, account: Id, challenge: Key, expect: &str| {
            json!({
                "kind": "enrollment",
                "name": name,
                "proof": to_hex(&proof),
                "origin": origin,
                "account": account.to_hex(),
                "challenge": challenge.to_hex(),
                "expect": expect,
            })
        };
    f.case(context(
        "fresh_proof",
        proof.to_bytes(),
        ORIGIN,
        laptop.account,
        CHALLENGE,
        "ok",
    ));
    f.case(context(
        "proof_for_another_origin",
        enroll(
            &laptop.keys,
            laptop.account,
            "https://evil.example",
            CHALLENGE,
        )
        .to_bytes(),
        ORIGIN,
        laptop.account,
        CHALLENGE,
        "origin_mismatch",
    ));
    let other = Actor::new("jo", "jo laptop");
    f.case(context(
        "proof_for_another_account",
        proof.to_bytes(),
        ORIGIN,
        other.account,
        CHALLENGE,
        "forbidden",
    ));
    let forged = sync_protocol::records::Signed::sign(proof.body.clone(), other.keys.signing());
    f.case(context(
        "proof_signed_by_another_key",
        forged.to_bytes(),
        ORIGIN,
        laptop.account,
        CHALLENGE,
        "signature_invalid",
    ));
    f.case(context(
        "proof_for_another_challenge",
        proof.to_bytes(),
        ORIGIN,
        laptop.account,
        Key([0x43; 32]),
        "challenge_invalid",
    ));
    let mut mismatch = proof.to_bytes();
    let device_at = 27 + 2 + ORIGIN.len() + 4 + 25 + 16;
    mismatch[device_at] ^= 1;
    f.case(context(
        "card_whose_device_id_doesnt_derive",
        mismatch,
        ORIGIN,
        laptop.account,
        CHALLENGE,
        "bad_request",
    ));

    // Encrypted device name record, payload and HPKE envelope (§7).
    let phone = Actor::new("ida", "ida phone");
    f.actor(&phone);
    let name_key = super::common::secret("ida laptop device name key");
    let payload = sync_protocol::records::DeviceNamePayload {
        name: sync_protocol::codec::Text::new("Ida's Laptop").unwrap(),
    };
    f.accept(
        "device_name_payload",
        "device_name_payload",
        &payload,
        None,
        Shape::Tagged,
    );
    let mut name_record = sync_protocol::records::DeviceName {
        account: laptop.account,
        device: laptop.device(),
        revision: 1,
        key_check: sync_protocol::types::Digest::ZERO,
        nonce: sync_protocol::types::Nonce::ZERO,
        ciphertext: sync_protocol::codec::Bytes::default(),
    };
    name_record.seal_payload(&payload, &name_key, sync_protocol::types::Nonce([0x31; 24]));
    let signed_name = sync_protocol::records::Signed::sign(name_record, laptop.keys.signing());
    f.accept_signed("device_name", "device_name", &signed_name, &laptop);
    f.case(json!({
        "kind": "device_name_open",
        "name": "device_name_opens_with_key",
        "record": to_hex(&signed_name.to_bytes()),
        "name_key": to_hex(name_key.expose()),
        "expect": to_hex(&payload.to_bytes()),
    }));
    f.case(json!({
        "kind": "device_name_open",
        "name": "device_name_wrong_key_refused",
        "record": to_hex(&signed_name.to_bytes()),
        "name_key": to_hex(super::common::secret("wrong device name key").expose()),
        "expect": "invalid",
    }));

    let mut rng = super::world::SeededRng::new("device name envelope");
    let env_header = sync_key_envelope::v2::DeviceNameEnvelopeHeader {
        account: laptop.account,
        device: laptop.device(),
        revision: 1,
        wrapping_device: laptop.device(),
    };
    let envelope = sync_key_envelope::v2::wrap_device_name_with_rng(
        &env_header,
        &name_key,
        &phone.card(),
        &laptop.keys,
        &mut rng,
    )
    .expect("wraps");
    f.accept_signed(
        "device_name_envelope",
        "device_name_envelope",
        &envelope,
        &laptop,
    );
    f.case(json!({
        "kind": "device_name_envelope_unwrap",
        "name": "device_name_envelope_opens_for_recipient",
        "envelope": to_hex(&envelope.to_bytes()),
        "recipient": "ida phone",
        "expect": to_hex(name_key.expose()),
    }));
    f.case(json!({
        "kind": "device_name_envelope_unwrap",
        "name": "device_name_envelope_refuses_other_recipient",
        "envelope": to_hex(&envelope.to_bytes()),
        "recipient": "ida laptop",
        "expect": "recipient",
    }));
    let mut wrong_rev = envelope.body.clone();
    wrong_rev.revision = 2;
    let wrong_rev = sync_protocol::records::Signed::sign(wrong_rev, laptop.keys.signing());
    f.case(json!({
        "kind": "device_name_envelope_unwrap",
        "name": "device_name_envelope_refuses_changed_revision",
        "envelope": to_hex(&wrong_rev.to_bytes()),
        "recipient": "ida phone",
        "expect": "open",
    }));
    f
}
