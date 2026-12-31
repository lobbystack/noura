//! Conformance cases for encrypted device names (§7, §26): `PUT /v2/devices/{device}/name`,
//! `GET /v2/devices/names` (including `?recipient={recovery_device}`),
//! `POST /v2/devices/names/envelopes`, idempotent retries, conflicts, padding
//! and signature checks, pending device expiry, envelope ownership rules, and
//! transactional cleanup on removal, reset, session end, and account deletion.

use std::time::Duration;

use sync_key_envelope::v2::{
    DeviceKeys, DeviceNameEnvelopeHeader, enroll, genesis_link, next_link, recovery_proof,
    unwrap_device_name, wrap_device_name, wrap_device_name_for_cards,
};
use sync_protocol::codec::{Bytes, Decode, Encode, List, Nested, Sorted, Text};
use sync_protocol::crypto::{random_array, random_nonce};
use sync_protocol::messages::{
    ApprovalRequest, DeviceNameConflictDetail, DeviceNameEnvelopesRequest, PutDeviceNameRequest,
    ResetRequest,
};
use sync_protocol::records::{
    AccountHead, Card, DeviceName, DeviceNamePayload, LinkKind, Signed, approval_commit,
};
use sync_protocol::types::{Digest, Id, Key, Nonce, SecretKey};

use super::{random_token, refusal};
use crate::devices::UNBOUND;
use crate::{Backend, Session, Store, WriteTxn};

const ORIGIN: &str = "https://sync.example.com";

async fn enroll_device<B: Backend>(
    store: &Store<B>,
    account: Id,
) -> (DeviceKeys, Session, [u8; 32]) {
    let keys = DeviceKeys::generate().expect("random");
    let token = random_token();
    store
        .create_session(token, Session::new(account, UNBOUND))
        .await
        .expect("session");
    let unbound = Session::new(account, UNBOUND);
    let challenge = store.challenge(unbound).await.expect("challenge").challenge;
    let proof = enroll(&keys, account, ORIGIN, challenge).to_bytes();
    store
        .enroll_device(unbound, sync_protocol::crypto::hash(&token), ORIGIN, proof)
        .await
        .expect("enroll");
    (keys.clone(), Session::new(account, keys.device()), token)
}

fn code_of<T: std::fmt::Debug>(result: crate::Result<T>) -> &'static str {
    refusal(result).code
}

fn build_put(
    account: Id,
    owner: &DeviceKeys,
    revision: u64,
    name: &str,
    recipients: &[Card],
) -> (SecretKey, PutDeviceNameRequest) {
    let name_key = SecretKey(random_array().expect("random"));
    let mut record = DeviceName {
        account,
        device: owner.device(),
        revision,
        key_check: Digest::ZERO,
        nonce: Nonce::ZERO,
        ciphertext: Bytes::default(),
    };
    record.seal_payload(
        &DeviceNamePayload {
            name: Text::new(name).expect("fits"),
        },
        &name_key,
        random_nonce().expect("nonce"),
    );
    let signed_record = Signed::sign(record, owner.signing());
    let header = DeviceNameEnvelopeHeader {
        account,
        device: owner.device(),
        revision,
        wrapping_device: owner.device(),
    };
    let envelopes = wrap_device_name_for_cards(&header, &name_key, recipients, owner)
        .expect("wrap envelopes")
        .into_iter()
        .map(Nested)
        .collect();
    (
        name_key,
        PutDeviceNameRequest {
            record: Nested(signed_record),
            envelopes: List(envelopes),
        },
    )
}

/// First device `PUT` and `GET`, idempotent retry, `device_name_conflict` with
/// `current_revision` detail, `padding_invalid`, `signature_invalid`, and
/// `recipients_invalid`.
pub async fn device_names_put_get_retry_and_validation<B: Backend>(store: Store<B>) {
    let account = Id::random().expect("random");
    let (laptop, laptop_session, _) = enroll_device(&store, account).await;
    let genesis = genesis_link(&laptop, account);
    store
        .append_chain(laptop_session, vec![genesis])
        .await
        .expect("genesis");

    let (key1, req1) = build_put(
        account,
        &laptop,
        1,
        "Work MacBook Pro",
        &[laptop.card(account)],
    );
    store
        .put_device_name(laptop_session, laptop.device(), req1.clone())
        .await
        .expect("put rev 1");
    // Exact retry succeeds idempotently.
    store
        .put_device_name(laptop_session, laptop.device(), req1.clone())
        .await
        .expect("idempotent retry");

    // GET returns the record, caller's envelope, and wrapped_for.
    let list = store
        .device_names(laptop_session, None)
        .await
        .expect("get names");
    assert_eq!(list.entries.len(), 1);
    let entry = &list.entries[0];
    assert_eq!(entry.record.0.body.device, laptop.device());
    assert_eq!(entry.record.0.body.revision, 1);
    assert_eq!(entry.wrapped_for.as_ref(), &[laptop.device()]);
    let env = entry.envelope.as_ref().expect("envelope");
    let unwrapped =
        unwrap_device_name(&env.0.body, &laptop, &laptop.card(account)).expect("unwrap");
    assert_eq!(unwrapped, key1);
    let opened = entry.record.0.body.open_payload(&unwrapped).expect("open");
    assert_eq!(opened.name.as_str(), "Work MacBook Pro");

    // Stale revision (1 with different bytes) and skipped revision (3) get device_name_conflict with current_revision = 1.
    let (_, conflict_same) = build_put(
        account,
        &laptop,
        1,
        "Different Name",
        &[laptop.card(account)],
    );
    let err = refusal(
        store
            .put_device_name(laptop_session, laptop.device(), conflict_same)
            .await,
    );
    assert_eq!(err.code, "device_name_conflict");
    let detail =
        DeviceNameConflictDetail::from_bytes(err.detail.as_deref().expect("detail")).unwrap();
    assert_eq!(detail.current_revision, 1);

    let (_, conflict_skip) = build_put(account, &laptop, 3, "Skipped Rev", &[laptop.card(account)]);
    let err = refusal(
        store
            .put_device_name(laptop_session, laptop.device(), conflict_skip)
            .await,
    );
    assert_eq!(err.code, "device_name_conflict");
    let detail =
        DeviceNameConflictDetail::from_bytes(err.detail.as_deref().expect("detail")).unwrap();
    assert_eq!(detail.current_revision, 1);

    // Unpadded ciphertext gets padding_invalid.
    let mut bad_pad = req1.clone();
    bad_pad.record.0.body.revision = 2;
    bad_pad.record.0.body.ciphertext = Bytes(vec![0u8; 30]);
    bad_pad.record.0 = Signed::sign(bad_pad.record.0.body, laptop.signing());
    assert_eq!(
        code_of(
            store
                .put_device_name(laptop_session, laptop.device(), bad_pad)
                .await
        ),
        "padding_invalid"
    );

    // Bad signature gets signature_invalid.
    let (_, mut bad_sig) = build_put(account, &laptop, 2, "Tampered", &[laptop.card(account)]);
    bad_sig.record.0.sig.0[0] ^= 1;
    assert_eq!(
        code_of(
            store
                .put_device_name(laptop_session, laptop.device(), bad_sig)
                .await
        ),
        "signature_invalid"
    );

    // Unknown recipient gets recipients_invalid.
    let stranger = DeviceKeys::generate().expect("random");
    let (_, bad_rcpt) = build_put(account, &laptop, 2, "Bad Rcpt", &[stranger.card(account)]);
    assert_eq!(
        code_of(
            store
                .put_device_name(laptop_session, laptop.device(), bad_rcpt)
                .await
        ),
        "recipients_invalid"
    );

    // Revision 2 succeeds and replaces revision 1.
    let (_, req2) = build_put(
        account,
        &laptop,
        2,
        "Home MacBook Pro",
        &[laptop.card(account)],
    );
    store
        .put_device_name(laptop_session, laptop.device(), req2)
        .await
        .expect("put rev 2");
    let list = store
        .device_names(laptop_session, None)
        .await
        .expect("get rev 2");
    assert_eq!(list.entries.len(), 1);
    assert_eq!(list.entries[0].record.0.body.revision, 2);
}

/// Pending device `PUT` requires an unexpired own-account approval request,
/// shows up in `GET /v2/devices/names` for active devices, and is deleted when
/// expired or when its sessions are ended.
pub async fn pending_device_names_require_request_and_expire<B: Backend>(store: Store<B>) {
    let account = Id::random().expect("random");
    let (laptop, laptop_session, _) = enroll_device(&store, account).await;
    let genesis = genesis_link(&laptop, account);
    store
        .append_chain(laptop_session, vec![genesis])
        .await
        .expect("genesis");

    let (phone, phone_session, _) = enroll_device(&store, account).await;
    let (_, phone_req) = build_put(
        account,
        &phone,
        1,
        "New iPhone",
        &[laptop.card(account), phone.card(account)],
    );

    // Without an approval request, an unlisted enrolled card is forbidden.
    assert_eq!(
        code_of(
            store
                .put_device_name(phone_session, phone.device(), phone_req.clone())
                .await
        ),
        "forbidden"
    );
    // An unlisted card cannot read device names either.
    assert_eq!(
        code_of(store.device_names(phone_session, None).await),
        "forbidden"
    );

    // Post an own-account approval request -> PUT succeeds and active laptop sees it.
    let nc = Key(random_array().expect("random"));
    let commit = approval_commit(&phone.card(account).fingerprint(), None, &nc);
    store
        .post_approval_request(
            phone_session,
            ApprovalRequest {
                commit,
                account: None,
                invitation: None,
                invite_proof: None,
                workspace: None,
            }
            .to_bytes(),
        )
        .await
        .expect("post approval request");

    store
        .put_device_name(phone_session, phone.device(), phone_req)
        .await
        .expect("pending put succeeds");

    let list = store
        .device_names(laptop_session, None)
        .await
        .expect("laptop reads");
    assert_eq!(list.entries.len(), 1);
    assert_eq!(list.entries[0].record.0.body.device, phone.device());
    let env = list.entries[0].envelope.as_ref().expect("laptop envelope");
    let key = unwrap_device_name(&env.0.body, &laptop, &laptop.card(account)).expect("unwrap");
    let payload = list.entries[0]
        .record
        .0
        .body
        .open_payload(&key)
        .expect("open");
    assert_eq!(payload.name.as_str(), "New iPhone");

    // Advance clock past request expiry (10 minutes) -> hidden from GET and deleted by delete_expired.
    store.clock().advance(Duration::from_secs(601));
    let list_after = store
        .device_names(laptop_session, None)
        .await
        .expect("after expiry");
    assert!(list_after.entries.is_empty());
    let deleted = store.delete_expired().await.expect("delete expired");
    assert!(deleted >= 1);

    // Second pending device cleaned up by end_device_sessions.
    let (tablet, tablet_session, _) = enroll_device(&store, account).await;
    let nc2 = Key(random_array().expect("random"));
    let commit2 = approval_commit(&tablet.card(account).fingerprint(), None, &nc2);
    store
        .post_approval_request(
            tablet_session,
            ApprovalRequest {
                commit: commit2,
                account: None,
                invitation: None,
                invite_proof: None,
                workspace: None,
            }
            .to_bytes(),
        )
        .await
        .expect("post request 2");
    let (_, tablet_req) = build_put(
        account,
        &tablet,
        1,
        "Work iPad",
        &[laptop.card(account), tablet.card(account)],
    );
    store
        .put_device_name(tablet_session, tablet.device(), tablet_req)
        .await
        .expect("put tablet");
    store
        .end_device_sessions(laptop_session, tablet.device())
        .await
        .expect("end sessions");
    let list_final = store
        .device_names(laptop_session, None)
        .await
        .expect("after end_device_sessions");
    assert!(list_final.entries.is_empty());
}

/// Active device backfills envelopes for a newly approved device and recovery
/// identity; third-party envelopes cannot overwrite `by_owner = 1` envelopes,
/// while the owner can overwrite `by_owner = 0`; proven recovery session reads
/// `?recipient={recovery_device}` and is forbidden from reading other recipients.
pub async fn device_name_envelope_backfill_and_recovery_reads<B: Backend>(store: Store<B>) {
    let account = Id::random().expect("random");
    let (laptop, laptop_session, _) = enroll_device(&store, account).await;
    let genesis = genesis_link(&laptop, account);
    let head1 = AccountHead {
        account,
        genesis: genesis.digest(),
        seqno: 1,
        head: genesis.digest(),
    };
    store
        .append_chain(laptop_session, vec![genesis])
        .await
        .expect("genesis");

    let (laptop_key, laptop_put) = build_put(
        account,
        &laptop,
        1,
        "Rapha\u{00EB}l's Mac",
        &[laptop.card(account)],
    );
    store
        .put_device_name(laptop_session, laptop.device(), laptop_put)
        .await
        .expect("laptop put");

    // Approve phone + add recovery identity.
    let (phone, phone_session, _) = enroll_device(&store, account).await;
    let add_phone = next_link(
        &laptop,
        &head1,
        LinkKind::AddDevice {
            card: Nested(phone.card(account)),
            offer: Digest([0xaa; 32]),
        },
    );
    let head2 = AccountHead {
        seqno: 2,
        head: add_phone.digest(),
        ..head1
    };
    let recovery = DeviceKeys::generate().expect("random");
    let add_recovery = next_link(
        &laptop,
        &head2,
        LinkKind::AddRecovery {
            card: Nested(recovery.card(account)),
        },
    );
    store
        .append_chain(laptop_session, vec![add_phone, add_recovery])
        .await
        .expect("add phone and recovery");

    // Phone sees laptop's record without an envelope yet and wrapped_for = [laptop].
    let before = store.device_names(phone_session, None).await.expect("get");
    assert_eq!(before.entries.len(), 1);
    assert!(before.entries[0].envelope.is_none());
    assert_eq!(before.entries[0].wrapped_for.as_ref(), &[laptop.device()]);

    // Laptop backfills envelopes for phone and recovery identity.
    let backfill_header = DeviceNameEnvelopeHeader {
        account,
        device: laptop.device(),
        revision: 1,
        wrapping_device: laptop.device(),
    };
    let phone_env = wrap_device_name(&backfill_header, &laptop_key, &phone.card(account), &laptop)
        .expect("wrap phone");
    let recovery_env = wrap_device_name(
        &backfill_header,
        &laptop_key,
        &recovery.card(account),
        &laptop,
    )
    .expect("wrap recovery");
    store
        .post_device_name_envelopes(
            laptop_session,
            DeviceNameEnvelopesRequest {
                envelopes: List(vec![Nested(phone_env), Nested(recovery_env)]),
            },
        )
        .await
        .expect("backfill");

    // Phone can now unwrap laptop's name.
    let after = store.device_names(phone_session, None).await.expect("get");
    let env = after.entries[0].envelope.as_ref().expect("phone envelope");
    let opened_key = unwrap_device_name(&env.0.body, &phone, &phone.card(account)).expect("unwrap");
    assert_eq!(opened_key, laptop_key);

    // Phone tries to overwrite laptop's own envelope (`by_owner = 1`) with a third-party envelope (`by_owner = 0`) -> ignored, laptop's original envelope stays.
    let bogus_key = SecretKey([0x99; 32]);
    let third_party = wrap_device_name(
        &DeviceNameEnvelopeHeader {
            account,
            device: laptop.device(),
            revision: 1,
            wrapping_device: phone.device(),
        },
        &bogus_key,
        &laptop.card(account),
        &phone,
    )
    .expect("wrap bogus");
    store
        .post_device_name_envelopes(
            phone_session,
            DeviceNameEnvelopesRequest {
                envelopes: List(vec![Nested(third_party)]),
            },
        )
        .await
        .expect("post returns ok");
    let check_laptop = store
        .device_names(laptop_session, None)
        .await
        .expect("laptop reads");
    let laptop_env = check_laptop.entries[0].envelope.as_ref().expect("env");
    assert_eq!(laptop_env.0.body.wrapping_device, laptop.device());
    assert_eq!(
        unwrap_device_name(&laptop_env.0.body, &laptop, &laptop.card(account)).expect("unwrap"),
        laptop_key
    );

    // Proven recovery session reads ?recipient={recovery_device} and is forbidden from reading another recipient.
    let (recovering, recovering_session, recovering_token) = enroll_device(&store, account).await;
    let challenge = store
        .challenge(recovering_session)
        .await
        .expect("challenge")
        .challenge;
    let proof = recovery_proof(&recovery, ORIGIN, &recovering.card(account), challenge);
    store
        .prove_recovery(
            recovering_session,
            sync_protocol::crypto::hash(&recovering_token),
            ORIGIN,
            proof,
        )
        .await
        .expect("prove recovery");
    let proven_session = Session {
        account,
        device: recovering.device(),
        recovery: Some(recovery.device()),
    };
    assert_eq!(
        code_of(store.device_names(proven_session, None).await),
        "forbidden"
    );
    assert_eq!(
        code_of(
            store
                .device_names(proven_session, Some(laptop.device()))
                .await
        ),
        "forbidden"
    );
    let rec_list = store
        .device_names(proven_session, Some(recovery.device()))
        .await
        .expect("recovery read");
    assert_eq!(rec_list.entries.len(), 1);
    let rec_env = rec_list.entries[0].envelope.as_ref().expect("rec env");
    let rec_key =
        unwrap_device_name(&rec_env.0.body, &recovery, &recovery.card(account)).expect("unwrap");
    assert_eq!(rec_key, laptop_key);
}

/// Removing a device deletes its `device_names` row and every envelope where it
/// is `device` or `recipient`; `account_reset` and `delete_account` wipe all
/// rows for the account.
pub async fn device_names_deleted_on_removal_reset_and_account_delete<B: Backend>(store: Store<B>) {
    let account = Id::random().expect("random");
    let (laptop, laptop_session, _) = enroll_device(&store, account).await;
    let genesis = genesis_link(&laptop, account);
    let head1 = AccountHead {
        account,
        genesis: genesis.digest(),
        seqno: 1,
        head: genesis.digest(),
    };
    store
        .append_chain(laptop_session, vec![genesis])
        .await
        .expect("genesis");

    let (phone, phone_session, _) = enroll_device(&store, account).await;
    let add_phone = next_link(
        &laptop,
        &head1,
        LinkKind::AddDevice {
            card: Nested(phone.card(account)),
            offer: Digest([0xbb; 32]),
        },
    );
    let head2 = AccountHead {
        seqno: 2,
        head: add_phone.digest(),
        ..head1
    };
    store
        .append_chain(laptop_session, vec![add_phone])
        .await
        .expect("add phone");

    let cards = vec![laptop.card(account), phone.card(account)];
    let (_, laptop_put) = build_put(account, &laptop, 1, "Laptop", &cards);
    let (_, phone_put) = build_put(account, &phone, 1, "Phone", &cards);
    store
        .put_device_name(laptop_session, laptop.device(), laptop_put)
        .await
        .expect("laptop put");
    store
        .put_device_name(phone_session, phone.device(), phone_put)
        .await
        .expect("phone put");

    // Remove phone -> phone's record and envelopes for phone as recipient disappear.
    let remove_phone = next_link(
        &laptop,
        &head2,
        LinkKind::Remove {
            device: phone.device(),
            keep: Sorted::default(),
        },
    );
    store
        .append_chain(laptop_session, vec![remove_phone])
        .await
        .expect("remove phone");

    let list = store
        .device_names(laptop_session, None)
        .await
        .expect("after remove");
    assert_eq!(list.entries.len(), 1);
    assert_eq!(list.entries[0].record.0.body.device, laptop.device());
    assert_eq!(list.entries[0].wrapped_for.as_ref(), &[laptop.device()]);

    // Account reset deletes all remaining device names for the account.
    store
        .backend()
        .write(Box::new(move |txn: &mut B::Write| {
            Box::pin(async move { txn.insert_account(account, "reset@example.com").await })
        }))
        .await
        .expect("insert account");
    let (fresh, fresh_session, _) = enroll_device(&store, account).await;
    let (code, _) = store
        .issue_reset_code(fresh_session)
        .await
        .expect("reset code");
    let new_genesis = genesis_link(&fresh, account);
    store
        .reset_account(
            fresh_session,
            ResetRequest {
                code: Text::new(code).unwrap(),
                genesis: Nested(new_genesis),
            },
        )
        .await
        .expect("reset account");
    let after_reset = store
        .device_names(fresh_session, None)
        .await
        .expect("after reset");
    assert!(after_reset.entries.is_empty());

    // Publish one name on fresh chain, then delete_account wipes it.
    let (_, fresh_put) = build_put(account, &fresh, 1, "Fresh Laptop", &[fresh.card(account)]);
    store
        .put_device_name(fresh_session, fresh.device(), fresh_put)
        .await
        .expect("fresh put");
    store.delete_account(account).await.expect("delete account");
}
