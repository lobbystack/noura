//! Run blob key envelopes (§35): a blob's fresh key opens only on the
//! recipient cards, and a removed card never gets an envelope again.

use sync_key_envelope::v2::{
    BlobEnvelopeHeader, DeviceKeys, EnvelopeError, genesis_link, next_link, unwrap_blob, wrap_blob,
    wrap_blob_for_cards,
};
use sync_protocol::codec::{Decode, Encode, Nested};
use sync_protocol::records::{BlobEnvelope, BlobEnvelopeKind, LinkKind, Signed, orb_key};
use sync_protocol::types::{Id, SecretKey};

const ACCOUNT: Id = Id([0x11; 16]);
const WORKSPACE: Id = Id([0x22; 16]);
const BLOB: Id = Id([0x33; 16]);

fn keys(name: &str) -> DeviceKeys {
    DeviceKeys::from_seeds(
        &sync_protocol::crypto::derive_key("noura test signing seed", name.as_bytes()),
        sync_protocol::crypto::derive_key("noura test hpke seed", name.as_bytes()),
    )
}

fn header(kind: BlobEnvelopeKind, slot: Id, wrapper: &DeviceKeys) -> BlobEnvelopeHeader {
    BlobEnvelopeHeader {
        workspace: WORKSPACE,
        kind,
        slot,
        wrapping_device: wrapper.device(),
    }
}

#[test]
fn envelopes() {
    let laptop = keys("laptop");
    let phone = keys("phone");
    let removed = keys("removed");
    let other_account = keys("bob");

    // An account chain where the laptop adds the phone and a card that is
    // later removed. Only the active cards at the head may receive a blob.
    let first = genesis_link(&laptop, ACCOUNT);
    let head = sync_protocol::records::AccountHead {
        account: ACCOUNT,
        genesis: first.digest(),
        seqno: 1,
        head: first.digest(),
    };
    let add_phone = next_link(
        &laptop,
        &head,
        LinkKind::AddDevice {
            card: Nested(phone.card(ACCOUNT)),
            offer: sync_protocol::types::Digest([1; 32]),
        },
    );
    let add_removed = next_link(
        &laptop,
        &sync_protocol::records::AccountHead {
            seqno: 2,
            head: add_phone.digest(),
            ..head
        },
        LinkKind::AddDevice {
            card: Nested(removed.card(ACCOUNT)),
            offer: sync_protocol::types::Digest([2; 32]),
        },
    );
    let remove = next_link(
        &laptop,
        &sync_protocol::records::AccountHead {
            seqno: 3,
            head: add_removed.digest(),
            ..head
        },
        LinkKind::Remove {
            device: removed.device(),
            keep: sync_protocol::codec::Sorted::default(),
        },
    );
    let chain = sync_protocol::account::AccountChain::verify(
        &[first, add_phone, add_removed, remove],
        &Default::default(),
    )
    .expect("the chain verifies");
    let active_cards: Vec<_> = chain
        .active_at(chain.head_seqno())
        .into_iter()
        .map(|state| state.card.clone())
        .collect();
    assert_eq!(active_cards.len(), 2);
    assert!(
        !active_cards
            .iter()
            .any(|card| card.device == removed.device())
    );

    let blob_key = SecretKey([0x5a; 32]);
    let blob_header = header(BlobEnvelopeKind::RunBlob, BLOB, &laptop);
    let envelopes = wrap_blob_for_cards(&blob_header, &blob_key, &active_cards, &laptop)
        .expect("envelopes wrap");
    assert_eq!(envelopes.len(), 2);
    assert!(
        !envelopes
            .iter()
            .any(|envelope| envelope.body.recipient == removed.device()),
        "a removed card's envelope is never written again after its removal"
    );

    // Only the recipient cards open the key; the removed card and another
    // account's device get `Recipient` for every envelope.
    for envelope in &envelopes {
        envelope
            .verify(&laptop.signing().public())
            .expect("signed by the wrapper");
        assert_eq!(envelope.body.workspace, WORKSPACE);
        assert_eq!(envelope.body.kind, BlobEnvelopeKind::RunBlob);
        assert_eq!(envelope.body.slot, BLOB);
        let opened = if envelope.body.recipient == laptop.device() {
            unwrap_blob(&envelope.body, &laptop, &laptop.card(ACCOUNT))
        } else {
            unwrap_blob(&envelope.body, &phone, &phone.card(ACCOUNT))
        };
        assert_eq!(opened, Ok(SecretKey([0x5a; 32])));
        for result in [
            unwrap_blob(&envelope.body, &removed, &removed.card(ACCOUNT)),
            unwrap_blob(&envelope.body, &other_account, &other_account.card(ACCOUNT)),
        ] {
            assert!(
                matches!(result, Err(EnvelopeError::Recipient)),
                "{result:?}"
            );
        }
    }

    // The envelope binds its kind and slot through the HPKE info.
    let state_header = header(
        BlobEnvelopeKind::BrowserState,
        orb_key(&WORKSPACE, "orb_01jd8x3k9q2m7v4c6b1n0p5r8t"),
        &laptop,
    );
    let state_envelope = wrap_blob(&state_header, &blob_key, &phone.card(ACCOUNT), &laptop)
        .expect("browser state envelope");
    assert_eq!(
        unwrap_blob(&state_envelope.body, &phone, &phone.card(ACCOUNT)),
        Ok(SecretKey([0x5a; 32]))
    );
    let mut moved: BlobEnvelope = state_envelope.body.clone();
    moved.kind = BlobEnvelopeKind::RunBlob;
    assert_eq!(
        unwrap_blob(&moved, &phone, &phone.card(ACCOUNT)),
        Err(EnvelopeError::Open)
    );
    let mut moved = state_envelope.body.clone();
    moved.slot = BLOB;
    assert_eq!(
        unwrap_blob(&moved, &phone, &phone.card(ACCOUNT)),
        Err(EnvelopeError::Open)
    );
    // A tampered ciphertext fails to open.
    let mut tampered = state_envelope.body.clone();
    let mut ciphertext = tampered.ciphertext.to_vec();
    ciphertext[0] ^= 1;
    tampered.ciphertext = sync_protocol::codec::ExactBytes::new(ciphertext).unwrap();
    assert_eq!(
        unwrap_blob(&tampered, &phone, &phone.card(ACCOUNT)),
        Err(EnvelopeError::Open)
    );
    // Envelopes round-trip as signed records.
    let signed = Signed::sign(state_envelope.body.clone(), laptop.signing());
    let bytes = signed.to_bytes();
    let decoded = Signed::<BlobEnvelope>::from_bytes(&bytes).unwrap();
    assert_eq!(decoded, signed);
}
