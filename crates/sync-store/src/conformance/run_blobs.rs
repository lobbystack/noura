//! Conformance cases for run blobs and browser state (§35): only the
//! lease's holder creates run blobs, only devices of the lease's account
//! read them, another member's device gets `forbidden`, uploads resume and
//! reject a wrong digest, a removed card gets no new envelope, blobs count
//! toward quota and disappear a day after their lease closes, and each
//! Orb's browser-state slot stays with its account.

use std::time::Duration;

use sync_key_envelope::v2::{BlobEnvelopeHeader, wrap_blob_for_cards};
use sync_protocol::blob::{SEGMENT_LEN, encrypt_blob};
use sync_protocol::codec::{Bytes, List, Nested, Sorted};
use sync_protocol::crypto::hash;
use sync_protocol::records::{
    BlobEnvelope, BlobEnvelopeKind, BrowserStateBody, CLOSED_KEPT_FOR, LeaseState, LinkKind,
    MAX_BLOB_RECIPIENTS, Signed, orb_key,
};
use sync_protocol::types::{Digest, Id, SecretKey};

use super::leases::{lease_of, member, record as lease_record};
use super::{World, refusal};
use crate::{Backend, RunBlobCreation, RunBlobRecorded, Store, decode_envelopes, encode_envelopes};

/// Declares one `#[tokio::test]` per run-blob conformance case.
#[macro_export]
macro_rules! run_blob_tests {
    ($open:path) => {
        $crate::run_blob_tests!(@cases $open;
            run_blobs_follow_the_lease,
            run_blob_transfers_resume,
            run_blobs_expire_and_count_toward_quota,
            browser_state_stays_with_the_account,
        );
    };
    (@cases $open:path; $($case:ident,)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                let (store, _guard) = $open().await;
                $crate::conformance::run_blobs::$case(store).await;
            }
        )*
    };
}

fn envelopes<B: Backend>(
    world: &World<B>,
    uploader: usize,
    kind: BlobEnvelopeKind,
    slot: Id,
    key: &SecretKey,
    recipients: &[usize],
) -> Vec<Signed<BlobEnvelope>> {
    let header = BlobEnvelopeHeader {
        workspace: world.workspace,
        kind,
        slot,
        wrapping_device: world.devices[uploader].id(),
    };
    let cards: Vec<_> = recipients
        .iter()
        .map(|&device| world.devices[device].keys.card(world.account))
        .collect();
    wrap_blob_for_cards(&header, key, &cards, &world.devices[uploader].keys)
        .expect("envelopes wrap")
}

/// A run blob's ciphertext, creation and envelope key.
fn run_blob_for(file_len: usize) -> (Id, Vec<u8>, RunBlobCreation, SecretKey) {
    let file: Vec<u8> = (0..file_len).map(|i| (i % 251) as u8).collect();
    let blob = Id::random().expect("random");
    let key = SecretKey::random().expect("random");
    let (ciphertext, blob_ref) = encrypt_blob(&file, blob, key.clone()).expect("encrypts");
    let creation = RunBlobCreation {
        blob,
        length: blob_ref.ciphertext_length,
        digest: blob_ref.ciphertext_digest,
    };
    (blob, ciphertext, creation, key)
}

async fn upload_run<B: Backend>(
    world: &World<B>,
    device: usize,
    lease: Id,
    blob: Id,
    ciphertext: &[u8],
) -> RunBlobRecorded {
    let mut last = None;
    for (index, segment) in ciphertext.chunks(SEGMENT_LEN).enumerate() {
        last = Some(
            world
                .store
                .record_run_blob_segment(
                    world.devices[device].session,
                    world.workspace,
                    lease,
                    blob,
                    (index * SEGMENT_LEN) as u64,
                    segment.len() as u64,
                    hash(segment),
                )
                .await
                .expect("run segment recorded"),
        );
    }
    last.expect("one segment at least")
}

/// A first lease record held by `device`, written as that device.
async fn hold<B: Backend>(world: &World<B>, lease: Id, device: usize) {
    let first = lease_record(
        world,
        lease,
        device,
        1,
        Some(device),
        LeaseState::Held,
        Digest::ZERO,
        60,
    );
    world
        .store
        .put_lease(world.devices[device].session, world.workspace, lease, first)
        .await
        .expect("lease taken");
}

pub async fn run_blobs_follow_the_lease<B: Backend>(store: Store<B>) {
    let mut world = World::new(store, 3).await;
    let other = member(&mut world).await.1;
    let w = world.workspace;
    let lease = lease_of(&world, "orb-run_blobs");
    hold(&world, lease, 0).await;

    let (blob, ciphertext, creation, key) = run_blob_for(1_400_000);

    // A non-holder of the same account can't create one; nor can a member
    // of another account; malformed lengths are refused before anything is
    // stored.
    let env = envelopes(&world, 0, BlobEnvelopeKind::RunBlob, blob, &key, &[0, 1, 2]);
    assert_eq!(
        refusal(
            world
                .store
                .create_run_blob(
                    world.devices[1].session,
                    w,
                    lease,
                    creation,
                    envelopes(&world, 1, BlobEnvelopeKind::RunBlob, blob, &key, &[0, 1, 2]),
                )
                .await
        )
        .code,
        "forbidden",
        "only the lease's holder creates run blobs"
    );
    let other_envs = envelopes(&world, 0, BlobEnvelopeKind::RunBlob, blob, &key, &[0]);
    assert_eq!(
        refusal(
            world
                .store
                .create_run_blob(other.session, w, lease, creation, other_envs)
                .await
        )
        .code,
        "forbidden"
    );
    let odd = RunBlobCreation {
        length: creation.length + 1,
        ..creation
    };
    assert_eq!(
        refusal(
            world
                .store
                .create_run_blob(world.devices[0].session, w, lease, odd, env.clone())
                .await
        )
        .code,
        "padding_invalid"
    );
    let huge = RunBlobCreation {
        length: 1 << 40,
        ..creation
    };
    assert_eq!(
        refusal(
            world
                .store
                .create_run_blob(world.devices[0].session, w, lease, huge, env.clone())
                .await
        )
        .code,
        "too_large"
    );

    let row = world
        .store
        .create_run_blob(world.devices[0].session, w, lease, creation, env.clone())
        .await
        .expect("the holder creates it");
    assert_eq!(row.lease, lease);
    assert_eq!(row.account, world.account);
    assert_eq!(row.device, world.devices[0].id());
    assert_eq!(row.envelopes, env);
    assert_eq!(row.offset, 0);
    assert!(!row.complete);
    // A retry returns the original row; another creation under the ID gets
    // id_conflict.
    assert_eq!(
        world
            .store
            .create_run_blob(world.devices[0].session, w, lease, creation, env.clone())
            .await
            .expect("retry"),
        row
    );
    let other_creation = RunBlobCreation {
        digest: Digest([9; 32]),
        ..creation
    };
    assert_eq!(
        refusal(
            world
                .store
                .create_run_blob(
                    world.devices[0].session,
                    w,
                    lease,
                    other_creation,
                    env.clone(),
                )
                .await
        )
        .code,
        "id_conflict"
    );

    // Wrong-device upload attempts are refused; the uploader resumes from
    // its offset and checks the digest.
    assert_eq!(
        refusal(
            world
                .store
                .run_blob_upload(world.devices[1].session, w, lease, blob)
                .await
        )
        .code,
        "forbidden"
    );
    let first_segment = &ciphertext[..SEGMENT_LEN];
    let recorded = world
        .store
        .record_run_blob_segment(
            world.devices[0].session,
            w,
            lease,
            blob,
            0,
            first_segment.len() as u64,
            hash(first_segment),
        )
        .await
        .expect("first segment");
    assert!(
        matches!(recorded, RunBlobRecorded::Stored(ref r) if r.offset == SEGMENT_LEN as u64 && !r.complete)
    );
    let rest = &ciphertext[SEGMENT_LEN..];
    assert_eq!(
        refusal(
            world
                .store
                .record_run_blob_segment(
                    world.devices[1].session,
                    w,
                    lease,
                    blob,
                    SEGMENT_LEN as u64,
                    rest.len() as u64,
                    hash(rest),
                )
                .await
        )
        .code,
        "forbidden"
    );

    // An interrupted transfer is read back with HEAD and resumed.
    let head = world
        .store
        .run_blob_upload(world.devices[0].session, w, lease, blob)
        .await
        .expect("HEAD");
    assert_eq!(head.row.offset, SEGMENT_LEN as u64);
    assert_eq!(head.segments, vec![hash(first_segment)]);
    let RunBlobRecorded::Stored(done) = world
        .store
        .record_run_blob_segment(
            world.devices[0].session,
            w,
            lease,
            blob,
            SEGMENT_LEN as u64,
            rest.len() as u64,
            hash(rest),
        )
        .await
        .expect("last segment")
    else {
        panic!("the digest matches");
    };
    assert!(done.complete);
    assert_eq!(done.offset, creation.length);
    assert_eq!(done.delete_after, None, "a live lease keeps its blobs");

    // The uploading device and its account's other devices read the
    // completed blob; another member's device gets `forbidden`.
    let served = world
        .store
        .run_blob_download(world.devices[1].session, w, lease, blob)
        .await
        .expect("another device of the account reads it");
    assert_eq!(served.segments.len(), 2);
    let served_own = world
        .store
        .run_blob_download(world.devices[0].session, w, lease, blob)
        .await
        .expect("the uploader reads it");
    assert_eq!(served_own.row.digest, creation.digest);
    let envs = world
        .store
        .run_blob_envelopes(world.devices[2].session, w, lease, blob)
        .await
        .expect("the account's devices read the envelopes");
    assert_eq!(envs, env);
    assert_eq!(
        refusal(
            world
                .store
                .run_blob_download(other.session, w, lease, blob)
                .await
        )
        .code,
        "forbidden",
        "another member's device gets forbidden"
    );
    assert_eq!(
        refusal(
            world
                .store
                .run_blob_envelopes(other.session, w, lease, blob)
                .await
        )
        .code,
        "forbidden"
    );

    // A hand-over moves creation to the new holder: the old holder can't
    // create one, and a different blob can be created by the new holder.
    let handed = lease_record(
        &world,
        lease,
        0,
        2,
        Some(1),
        LeaseState::Held,
        // The held record's digest is the first lease record's digest; it
        // is found by reading the server's record.
        {
            let current = world
                .store
                .read_lease(world.devices[0].session, w, lease)
                .await
                .expect("lease")
                .record
                .0;
            current.digest()
        },
        60,
    );
    world
        .store
        .put_lease(world.devices[0].session, w, lease, handed)
        .await
        .expect("handed over");
    let (next_blob, _, next_creation, next_key) = run_blob_for(100);
    assert_eq!(
        refusal(
            world
                .store
                .create_run_blob(
                    world.devices[0].session,
                    w,
                    lease,
                    next_creation,
                    envelopes(
                        &world,
                        0,
                        BlobEnvelopeKind::RunBlob,
                        next_blob,
                        &next_key,
                        &[0, 1, 2],
                    ),
                )
                .await
        )
        .code,
        "forbidden",
        "the previous holder no longer creates run blobs"
    );
    world
        .store
        .create_run_blob(
            world.devices[1].session,
            w,
            lease,
            next_creation,
            envelopes(
                &world,
                1,
                BlobEnvelopeKind::RunBlob,
                next_blob,
                &next_key,
                &[0, 1, 2],
            ),
        )
        .await
        .expect("the new holder creates one");

    // A removed card's envelope is refused by the verified policy.
    let removed = world.devices[2].id();
    let head = world
        .append_link(
            0,
            LinkKind::Remove {
                device: removed,
                keep: Sorted::default(),
            },
        )
        .await;
    let change = world.change(
        0,
        vec![head],
        sync_protocol::records::PolicyKind::AccountHeads,
    );
    let domain = world.domain;
    world.inject_policy(change, vec![domain], None).await;
    let (after_blob, _, after_creation, after_key) = run_blob_for(100);
    // Hand the lease back to device 0 so it is the holder again.
    let current = world
        .store
        .read_lease(world.devices[0].session, w, lease)
        .await
        .expect("lease")
        .record
        .0;
    let back = lease_record(
        &world,
        lease,
        1,
        current.body.epoch + 1,
        Some(0),
        LeaseState::Held,
        current.digest(),
        60,
    );
    world
        .store
        .put_lease(world.devices[1].session, w, lease, back)
        .await
        .expect("back to device 0");
    let stale_envs = envelopes(
        &world,
        0,
        BlobEnvelopeKind::RunBlob,
        after_blob,
        &after_key,
        &[0, 1, 2],
    );
    assert_eq!(
        refusal(
            world
                .store
                .create_run_blob(
                    world.devices[0].session,
                    w,
                    lease,
                    after_creation,
                    stale_envs,
                )
                .await
        )
        .code,
        "recipients_invalid",
        "a removed card's envelope isn't written again"
    );
    let active_envs = envelopes(
        &world,
        0,
        BlobEnvelopeKind::RunBlob,
        after_blob,
        &after_key,
        &[0, 1],
    );
    world
        .store
        .create_run_blob(
            world.devices[0].session,
            w,
            lease,
            after_creation,
            active_envs.clone(),
        )
        .await
        .expect("active cards only");
    assert_eq!(
        refusal(
            world
                .store
                .run_blob_download(world.devices[2].session, w, lease, blob)
                .await
        )
        .code,
        "forbidden",
        "a removed device reads nothing"
    );
    // The envelopes round-trip through the store's encoding.
    assert_eq!(
        decode_envelopes(&encode_envelopes(&active_envs)).unwrap(),
        active_envs
    );
    assert!(active_envs.len() <= MAX_BLOB_RECIPIENTS);
}

pub async fn run_blob_transfers_resume<B: Backend>(store: Store<B>) {
    let world = World::new(store, 2).await;
    let w = world.workspace;
    let lease = lease_of(&world, "orb-run_resume");
    hold(&world, lease, 0).await;
    let (blob, ciphertext, creation, key) = run_blob_for(1_200_000);
    let env = envelopes(&world, 0, BlobEnvelopeKind::RunBlob, blob, &key, &[0, 1]);
    world
        .store
        .create_run_blob(world.devices[0].session, w, lease, creation, env)
        .await
        .expect("created");

    // Wrong offset, a segment shorter than the rest, and a wrong digest.
    let seg = &ciphertext[..SEGMENT_LEN];
    assert_eq!(
        refusal(
            world
                .store
                .record_run_blob_segment(
                    world.devices[0].session,
                    w,
                    lease,
                    blob,
                    SEGMENT_LEN as u64,
                    seg.len() as u64,
                    hash(seg),
                )
                .await
        )
        .code,
        "blob_offset_conflict"
    );
    assert_eq!(
        refusal(
            world
                .store
                .record_run_blob_segment(
                    world.devices[0].session,
                    w,
                    lease,
                    blob,
                    0,
                    100,
                    hash(&seg[..100]),
                )
                .await
        )
        .code,
        "bad_request"
    );
    // The uploader can abandon and clean up an incomplete upload.
    let segments = world
        .store
        .record_run_blob_segment(
            world.devices[0].session,
            w,
            lease,
            blob,
            0,
            seg.len() as u64,
            hash(seg),
        )
        .await
        .expect("first segment");
    assert!(matches!(segments, RunBlobRecorded::Stored(_)));
    let abandoned = world
        .store
        .abandon_run_blob(world.devices[0].session, w, lease, blob)
        .await
        .expect("abandoned");
    assert_eq!(abandoned, vec![hash(seg)]);
    assert_eq!(
        refusal(
            world
                .store
                .run_blob_upload(world.devices[0].session, w, lease, blob)
                .await
        )
        .code,
        "not_found"
    );

    // A mismatching final segment discards the whole upload and returns
    // its segments for deletion.
    let env = envelopes(&world, 0, BlobEnvelopeKind::RunBlob, blob, &key, &[0, 1]);
    world
        .store
        .create_run_blob(world.devices[0].session, w, lease, creation, env)
        .await
        .expect("created again");
    let mut wrong = ciphertext.clone();
    let last = wrong.len() - 1;
    wrong[last] ^= 1;
    let RunBlobRecorded::Discarded(stored) = upload_run(&world, 0, lease, blob, &wrong).await
    else {
        panic!("the digest misses");
    };
    assert_eq!(stored.len(), 2);
    assert_eq!(
        refusal(
            world
                .store
                .run_blob_upload(world.devices[0].session, w, lease, blob)
                .await
        )
        .code,
        "not_found"
    );
}

pub async fn run_blobs_expire_and_count_toward_quota<B: Backend>(store: Store<B>) {
    let length = 1_500_000;
    let (_, ciphertext, creation, key) = run_blob_for(length);
    let quota = 8_000_000;
    let store = store.with_retention(crate::Retention {
        quota_bytes: Some(quota),
        ..crate::Retention::default()
    });
    let world = World::new(store, 2).await;
    let w = world.workspace;
    let lease = lease_of(&world, "orb-run_expiry");
    hold(&world, lease, 0).await;
    let base_usage = world.usage().await.0;
    let blob = creation.blob;
    let env = envelopes(&world, 0, BlobEnvelopeKind::RunBlob, blob, &key, &[0, 1]);
    world
        .store
        .create_run_blob(world.devices[0].session, w, lease, creation, env)
        .await
        .expect("created");
    let during = world.usage().await.0;
    assert_eq!(
        during,
        base_usage + creation.length,
        "a run blob counts toward the workspace's quota"
    );
    upload_run(&world, 0, lease, blob, &ciphertext).await;
    assert_eq!(world.usage().await.0, during);
    // A second upload past the quota is refused, and rolls back.
    let (_, _, big_creation, big_key) = run_blob_for(7_000_000);
    let big_env = envelopes(
        &world,
        0,
        BlobEnvelopeKind::RunBlob,
        big_creation.blob,
        &big_key,
        &[0, 1],
    );
    assert_eq!(
        refusal(
            world
                .store
                .create_run_blob(world.devices[0].session, w, lease, big_creation, big_env)
                .await
        )
        .code,
        "quota_exceeded"
    );
    assert_eq!(world.usage().await.0, during);

    // Close the lease. The blob stays readable and counted until 24 hours
    // after the close, then disappears and frees its usage.
    let before_close = world.store.clock().now();
    let current = world
        .store
        .read_lease(world.devices[0].session, w, lease)
        .await
        .expect("lease")
        .record
        .0;
    let closed = lease_record(
        &world,
        lease,
        0,
        2,
        None,
        LeaseState::Closed,
        current.digest(),
        60,
    );
    world
        .store
        .put_lease(world.devices[0].session, w, lease, closed)
        .await
        .expect("closed");
    let row = world
        .store
        .run_blob_download(world.devices[0].session, w, lease, blob)
        .await
        .expect("still there after close")
        .row;
    let delete_after = row
        .delete_after
        .expect("a closed lease schedules collection");
    assert!(delete_after >= before_close + CLOSED_KEPT_FOR);
    assert!(delete_after <= world.store.clock().now() + CLOSED_KEPT_FOR);
    // Stop well short of `delete_after` so a wall-clock tick during the
    // test cannot cross the deletion threshold.
    let margin = 60;
    world
        .store
        .clock()
        .advance(Duration::from_secs(CLOSED_KEPT_FOR - margin));
    assert!(
        world
            .store
            .collectable_run_blobs()
            .await
            .expect("due")
            .is_empty()
    );
    assert_eq!(
        world
            .store
            .run_blob_download(world.devices[0].session, w, lease, blob)
            .await
            .expect("still there before deletion")
            .row
            .blob,
        blob
    );
    assert_eq!(world.usage().await.0, during, "quota counts it until then");
    world.store.clock().advance(Duration::from_secs(margin + 5));
    assert_eq!(
        refusal(
            world
                .store
                .run_blob_download(world.devices[0].session, w, lease, blob)
                .await
        )
        .code,
        "not_found",
        "a day after the lease closes it is gone"
    );
    let due = world
        .store
        .collectable_run_blobs()
        .await
        .expect("collectable");
    assert_eq!(due.len(), 1);
    let target = due[0];
    let segments = world
        .store
        .mark_run_blob(target)
        .await
        .expect("marked")
        .expect("segments");
    assert_eq!(segments.len(), 2);
    assert_eq!(world.usage().await.0, base_usage, "marking frees the quota");
    world.store.finish_run_blob(target).await.expect("finished");
    assert!(
        world
            .store
            .collectable_run_blobs()
            .await
            .expect("due")
            .is_empty()
    );
    assert_eq!(world.usage().await.0, base_usage);
}

pub async fn browser_state_stays_with_the_account<B: Backend>(store: Store<B>) {
    let mut world = World::new(store, 2).await;
    let other = member(&mut world).await.1;
    let w = world.workspace;
    let orb_id = "orb_01jd8x3k9q2m7v4c6b1n0p5r8t";
    let key_id = orb_key(&w, orb_id);
    let (blob, ciphertext, creation, key) = run_blob_for(10_000);
    let _ = blob;
    let body = BrowserStateBody {
        length: creation.length,
        digest: creation.digest,
        envelopes: List(
            envelopes(
                &world,
                0,
                BlobEnvelopeKind::BrowserState,
                key_id,
                &key,
                &[0, 1],
            )
            .into_iter()
            .map(Nested)
            .collect(),
        ),
        data: Bytes::new(ciphertext.clone()).expect("fits"),
    };
    world
        .store
        .put_browser_state(world.devices[0].session, w, key_id, body.clone())
        .await
        .expect("stored");
    let read = world
        .store
        .read_browser_state(world.devices[1].session, w, key_id)
        .await
        .expect("the account's other device reads it");
    assert_eq!(read, body);
    assert_eq!(
        refusal(
            world
                .store
                .read_browser_state(other.session, w, key_id)
                .await
        )
        .code,
        "forbidden",
        "another member's device gets forbidden"
    );
    // A malformed digest or length is refused.
    let mut bad = body.clone();
    bad.digest = Digest([3; 32]);
    assert_eq!(
        refusal(
            world
                .store
                .put_browser_state(world.devices[0].session, w, key_id, bad)
                .await
        )
        .code,
        "blob_digest_mismatch"
    );
    let mut bad = body.clone();
    bad.length += 1;
    assert_eq!(
        refusal(
            world
                .store
                .put_browser_state(world.devices[0].session, w, key_id, bad)
                .await
        )
        .code,
        "padding_invalid"
    );
    // A replacement replaces one row per Orb, and counts toward quota.
    let (_, new_ciphertext, new_creation, new_key) = run_blob_for(20_000);
    let base_usage = world.usage().await.0 - creation.length;
    let replacement = BrowserStateBody {
        length: new_creation.length,
        digest: new_creation.digest,
        envelopes: List(
            envelopes(
                &world,
                1,
                BlobEnvelopeKind::BrowserState,
                key_id,
                &new_key,
                &[0, 1],
            )
            .into_iter()
            .map(Nested)
            .collect(),
        ),
        data: Bytes::new(new_ciphertext).expect("fits"),
    };
    world
        .store
        .put_browser_state(world.devices[1].session, w, key_id, replacement.clone())
        .await
        .expect("replaced");
    assert_eq!(
        world
            .store
            .read_browser_state(world.devices[0].session, w, key_id)
            .await
            .expect("read"),
        replacement
    );
    assert_eq!(world.usage().await.0, base_usage + new_creation.length);
    assert_eq!(
        refusal(
            world
                .store
                .read_browser_state(world.devices[0].session, w, Id::random().expect("random"))
                .await
        )
        .code,
        "not_found"
    );
}
