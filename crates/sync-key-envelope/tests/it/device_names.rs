//! Encrypted device name key envelopes (§7): round-trip wrapping, recipient
//! binding, HPKE info tampering, and ciphertext tampering.

use sync_key_envelope::v2::{
    DeviceKeys, DeviceNameEnvelopeHeader, EnvelopeError, unwrap_device_name, wrap_device_name,
    wrap_device_name_for_cards,
};
use sync_protocol::codec::{Bytes, Decode, Encode, ExactBytes, Text};
use sync_protocol::records::{DeviceName, DeviceNamePayload, Signed};
use sync_protocol::types::{Digest, Id, Nonce, SecretKey};

const ACCOUNT: Id = Id([0x11; 16]);

fn keys(name: &str) -> DeviceKeys {
    DeviceKeys::from_seeds(
        &sync_protocol::crypto::derive_key("noura test signing seed", name.as_bytes()),
        sync_protocol::crypto::derive_key("noura test hpke seed", name.as_bytes()),
    )
}

#[test]
fn device_name_envelopes_wrap_unwrap_and_bind_header() {
    let laptop = keys("laptop");
    let phone = keys("phone");
    let recovery = keys("recovery");
    let outsider = keys("outsider");

    let name_key = SecretKey([0x7b; 32]);
    let mut record = DeviceName {
        account: ACCOUNT,
        device: laptop.device(),
        revision: 1,
        key_check: Digest::ZERO,
        nonce: Nonce::ZERO,
        ciphertext: Bytes::default(),
    };
    let payload = DeviceNamePayload {
        name: Text::new("Rapha\u{00EB}l's MacBook Pro").unwrap(),
    };
    record.seal_payload(&payload, &name_key, Nonce([0x22; 24]));
    assert_eq!(record.ciphertext.len(), 272);
    let signed_record = Signed::sign(record, laptop.signing());

    let header = DeviceNameEnvelopeHeader {
        account: ACCOUNT,
        device: laptop.device(),
        revision: 1,
        wrapping_device: laptop.device(),
    };
    let recipients = vec![
        laptop.card(ACCOUNT),
        phone.card(ACCOUNT),
        recovery.card(ACCOUNT),
    ];
    let envelopes = wrap_device_name_for_cards(&header, &name_key, &recipients, &laptop)
        .expect("wrap for all recipients");
    assert_eq!(envelopes.len(), 3);

    for (envelope, recipient) in envelopes.iter().zip([&laptop, &phone, &recovery]) {
        envelope
            .verify(&laptop.signing().public())
            .expect("envelope verifies under wrapper");
        let opened_key = unwrap_device_name(&envelope.body, recipient, &recipient.card(ACCOUNT))
            .expect("recipient unwraps");
        assert_eq!(opened_key, name_key);
        let opened_payload = signed_record
            .body
            .open_payload(&opened_key)
            .expect("payload opens");
        assert_eq!(opened_payload.name.as_str(), "Rapha\u{00EB}l's MacBook Pro");

        // Outsider gets Recipient mismatch.
        assert_eq!(
            unwrap_device_name(&envelope.body, &outsider, &outsider.card(ACCOUNT)),
            Err(EnvelopeError::Recipient)
        );
    }

    // Header fields are bound into HPKE info.
    let phone_env = wrap_device_name(&header, &name_key, &phone.card(ACCOUNT), &laptop).unwrap();
    let mut wrong_rev = phone_env.body.clone();
    wrong_rev.revision = 2;
    assert_eq!(
        unwrap_device_name(&wrong_rev, &phone, &phone.card(ACCOUNT)),
        Err(EnvelopeError::Open)
    );

    let mut wrong_device = phone_env.body.clone();
    wrong_device.device = phone.device();
    assert_eq!(
        unwrap_device_name(&wrong_device, &phone, &phone.card(ACCOUNT)),
        Err(EnvelopeError::Open)
    );

    let mut wrong_account = phone_env.body.clone();
    wrong_account.account = Id([0x99; 16]);
    assert_eq!(
        unwrap_device_name(&wrong_account, &phone, &phone.card(ACCOUNT)),
        Err(EnvelopeError::Open)
    );

    // Tampered ciphertext fails HPKE open.
    let mut tampered = phone_env.body.clone();
    let mut ct = tampered.ciphertext.to_vec();
    ct[0] ^= 1;
    tampered.ciphertext = ExactBytes::new(ct).unwrap();
    assert_eq!(
        unwrap_device_name(&tampered, &phone, &phone.card(ACCOUNT)),
        Err(EnvelopeError::Open)
    );

    // Wire round-trip.
    let encoded = phone_env.to_bytes();
    let decoded = Signed::<sync_protocol::records::DeviceNameEnvelope>::from_bytes(&encoded)
        .expect("decodes");
    assert_eq!(decoded, phone_env);
}
