//! Run leases (§34): the four transitions the server accepts, a
//! `lease_conflict` carrying the record it holds for anything else, one
//! winner among devices that race for a lease, expiry by the server's
//! clock, move requests, reads by the lease's account alone, the limit of
//! 256 active leases, closed leases going after a day, and `lease` frames.

use std::sync::Arc;
use std::time::Duration;

use sync_protocol::codec::{Decode, Encode};
use sync_protocol::messages::Frame;
use sync_protocol::records::{
    LEASE_TTL, LeaseFrame, LeaseRequest, LeaseState, MAX_ACTIVE_LEASES, Role, RunLease, Signed,
    lease_id,
};
use sync_protocol::types::{Digest, Id};

use sync_protocol::records::PolicyKind;

use super::{Device, World, account, head_of, random_token, refusal};
use crate::{Backend, Session, Store};

/// A member account with one device, added to the world's workspace as an
/// editor, with a session: its account and its device.
pub async fn member<B: Backend>(world: &mut World<B>) -> (Id, Device) {
    let (member, mut keys, links) = account(1);
    world
        .store
        .append_account_links(links.clone())
        .await
        .expect("chain");
    let add = world.change(
        0,
        vec![head_of(&world.links), head_of(&links)],
        PolicyKind::AddMember {
            account: member,
            role: Role::Editor,
            invitation: Id::random().expect("random"),
        },
    );
    world.inject_policy(add, vec![world.domain], None).await;
    let keys = keys.remove(0);
    let session = Session::new(member, keys.device());
    let token = random_token();
    world
        .store
        .create_session(token, session)
        .await
        .expect("session stored");
    (
        member,
        Device {
            keys,
            session,
            token,
        },
    )
}

/// Declares one `#[tokio::test]` per lease case, for a store's tests to
/// put in a `leases` module.
#[macro_export]
macro_rules! lease_tests {
    ($open:path) => {
        $crate::lease_tests!(@cases $open;
            transitions_follow_section_34,
            a_stale_previous_conflicts,
            a_renewal_by_another_device_conflicts,
            a_takeover_before_expiry_conflicts,
            an_epoch_that_skips_conflicts,
            a_device_of_another_account_conflicts,
            another_accounts_leases_stand_apart,
            one_winner,
            server_clock_decides,
            move_requests_and_reads_stay_with_the_account,
            an_account_holds_256_active_leases,
            closed_leases_go_after_a_day,
            lease_frames_reach_the_accounts_devices,
        );
    };
    (@cases $open:path; $($case:ident,)*) => {
        $(
            #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
            async fn $case() {
                let (store, _guard) = $open().await;
                $crate::conformance::leases::$case(store).await;
            }
        )*
    };
}

/// A lease of the world's workspace for the run `run`.
pub fn lease_of<B: Backend>(world: &World<B>, run: &str) -> Id {
    lease_id(&world.workspace, run)
}

/// A record of `lease` signed by the world's device `signer`.
#[allow(clippy::too_many_arguments)]
pub fn record<B: Backend>(
    world: &World<B>,
    lease: Id,
    signer: usize,
    epoch: u64,
    holder: Option<usize>,
    state: LeaseState,
    previous: Digest,
    ttl: u32,
) -> Signed<RunLease> {
    Signed::sign(
        RunLease {
            workspace: world.workspace,
            lease,
            account: world.account,
            epoch,
            holder: holder.map(|holder| world.devices[holder].id()),
            previous,
            ttl,
            state,
            signer: world.devices[signer].id(),
        },
        world.devices[signer].keys.signing(),
    )
}

/// The first record of `lease`, by `signer`, who holds it.
pub fn first<B: Backend>(world: &World<B>, lease: Id, signer: usize) -> Signed<RunLease> {
    record(
        world,
        lease,
        signer,
        1,
        Some(signer),
        LeaseState::Held,
        Digest::ZERO,
        LEASE_TTL,
    )
}

/// Writes `record` as its signer.
async fn put<B: Backend>(
    world: &World<B>,
    signer: usize,
    record: &Signed<RunLease>,
) -> crate::Result<()> {
    world
        .store
        .put_lease(
            world.devices[signer].session,
            world.workspace,
            record.body.lease,
            record.clone(),
        )
        .await
}

/// Writes `next` and checks that it gets `lease_conflict` carrying
/// `held`, the record the server holds.
async fn conflicts<B: Backend>(
    world: &World<B>,
    signer: usize,
    next: &Signed<RunLease>,
    held: &Signed<RunLease>,
) {
    let refused = refusal(put(world, signer, next).await);
    assert_eq!(refused.code, "lease_conflict", "{refused:?}");
    assert_eq!(
        refused.detail.as_deref(),
        Some(&held.to_bytes()[..]),
        "the conflict carries the record the server holds"
    );
}

/// The record the server holds for `lease`, read by `reader`.
async fn current<B: Backend>(world: &World<B>, reader: usize, lease: Id) -> Signed<RunLease> {
    world
        .store
        .read_lease(world.devices[reader].session, world.workspace, lease)
        .await
        .expect("read")
        .record
        .0
}

/// A first record, renewals by the holder, a hand-over, a release, a
/// takeover of the released lease and a close each follow the record the
/// server holds; a closed lease takes nothing more.
pub async fn transitions_follow_section_34<B: Backend>(store: Store<B>) {
    let world = World::new(store, 3).await;
    let lease = lease_of(&world, "orb-run_01");
    let taken = first(&world, lease, 0);
    put(&world, 0, &taken).await.expect("a first record");
    put(&world, 0, &taken)
        .await
        .expect("a retry of the record the server holds succeeds again");
    assert_eq!(current(&world, 1, lease).await, taken);

    let renewed = record(
        &world,
        lease,
        0,
        1,
        Some(0),
        LeaseState::Held,
        taken.digest(),
        90,
    );
    put(&world, 0, &renewed).await.expect("a renewal");
    let handed = record(
        &world,
        lease,
        0,
        2,
        Some(1),
        LeaseState::Held,
        renewed.digest(),
        LEASE_TTL,
    );
    put(&world, 0, &handed).await.expect("a hand-over");
    let released = record(
        &world,
        lease,
        1,
        3,
        None,
        LeaseState::Released,
        handed.digest(),
        LEASE_TTL,
    );
    put(&world, 1, &released).await.expect("a release");
    let taken_over = record(
        &world,
        lease,
        2,
        4,
        Some(2),
        LeaseState::Held,
        released.digest(),
        LEASE_TTL,
    );
    put(&world, 2, &taken_over)
        .await
        .expect("a takeover of a released lease");
    let closed = record(
        &world,
        lease,
        2,
        5,
        None,
        LeaseState::Closed,
        taken_over.digest(),
        LEASE_TTL,
    );
    put(&world, 2, &closed).await.expect("a close");
    let again = record(
        &world,
        lease,
        0,
        6,
        Some(0),
        LeaseState::Held,
        closed.digest(),
        LEASE_TTL,
    );
    conflicts(&world, 0, &again, &closed).await;

    // A record that names another workspace or lease than the route, or
    // that another device sends, is refused before it reaches the lease.
    let other = lease_of(&world, "orb-run_02");
    assert_eq!(
        refusal(
            world
                .store
                .put_lease(
                    world.devices[0].session,
                    world.workspace,
                    other,
                    taken.clone()
                )
                .await
        )
        .code,
        "bad_request"
    );
    let fresh = first(&world, other, 0);
    assert_eq!(
        refusal(
            world
                .store
                .put_lease(world.devices[1].session, world.workspace, other, fresh)
                .await
        )
        .code,
        "forbidden"
    );
}

/// A record whose `previous` isn't the record the server holds.
pub async fn a_stale_previous_conflicts<B: Backend>(store: Store<B>) {
    let world = World::new(store, 2).await;
    let lease = lease_of(&world, "orb-run_01");
    let taken = first(&world, lease, 0);
    put(&world, 0, &taken).await.expect("taken");
    let renewed = record(
        &world,
        lease,
        0,
        1,
        Some(0),
        LeaseState::Held,
        taken.digest(),
        LEASE_TTL,
    );
    put(&world, 0, &renewed).await.expect("renewed");
    let stale = record(
        &world,
        lease,
        0,
        1,
        Some(0),
        LeaseState::Held,
        taken.digest(),
        30,
    );
    conflicts(&world, 0, &stale, &renewed).await;
}

/// A device that doesn't hold the lease renews it.
pub async fn a_renewal_by_another_device_conflicts<B: Backend>(store: Store<B>) {
    let world = World::new(store, 2).await;
    let lease = lease_of(&world, "orb-run_01");
    let taken = first(&world, lease, 0);
    put(&world, 0, &taken).await.expect("taken");
    let renewal = record(
        &world,
        lease,
        1,
        1,
        Some(0),
        LeaseState::Held,
        taken.digest(),
        LEASE_TTL,
    );
    conflicts(&world, 1, &renewal, &taken).await;
    // Nor may it hand the run over or release it.
    let release = record(
        &world,
        lease,
        1,
        2,
        None,
        LeaseState::Released,
        taken.digest(),
        LEASE_TTL,
    );
    conflicts(&world, 1, &release, &taken).await;
}

/// A takeover of a held lease whose last write is younger than its `ttl`.
pub async fn a_takeover_before_expiry_conflicts<B: Backend>(store: Store<B>) {
    let world = World::new(store, 2).await;
    let lease = lease_of(&world, "orb-run_01");
    let taken = first(&world, lease, 0);
    put(&world, 0, &taken).await.expect("taken");
    let takeover = record(
        &world,
        lease,
        1,
        2,
        Some(1),
        LeaseState::Held,
        taken.digest(),
        LEASE_TTL,
    );
    conflicts(&world, 1, &takeover, &taken).await;
}

/// A record whose epoch skips one, from the holder or as a takeover, and a
/// first record at another epoch than 1.
pub async fn an_epoch_that_skips_conflicts<B: Backend>(store: Store<B>) {
    let world = World::new(store, 2).await;
    let lease = lease_of(&world, "orb-run_01");
    let at_two = record(
        &world,
        lease,
        0,
        2,
        Some(0),
        LeaseState::Held,
        Digest::ZERO,
        LEASE_TTL,
    );
    let refused = refusal(put(&world, 0, &at_two).await);
    assert_eq!(refused.code, "lease_conflict");
    assert_eq!(refused.detail, None, "no record to carry");
    let taken = first(&world, lease, 0);
    put(&world, 0, &taken).await.expect("taken");
    let skipped = record(
        &world,
        lease,
        0,
        3,
        Some(1),
        LeaseState::Held,
        taken.digest(),
        LEASE_TTL,
    );
    conflicts(&world, 0, &skipped, &taken).await;
    world.store.clock().advance(Duration::from_secs(120));
    let late = record(
        &world,
        lease,
        1,
        3,
        Some(1),
        LeaseState::Held,
        taken.digest(),
        LEASE_TTL,
    );
    conflicts(&world, 1, &late, &taken).await;
}

/// A device of another account in the workspace, as holder, as signer, or
/// as the account a takeover names.
pub async fn a_device_of_another_account_conflicts<B: Backend>(store: Store<B>) {
    let mut world = World::new(store, 2).await;
    let (other_account, other_device) = member(&mut world).await;
    let (other_keys, other) = (other_device.keys, other_device.session);
    let lease = lease_of(&world, "orb-run_01");
    let taken = first(&world, lease, 0);
    put(&world, 0, &taken).await.expect("taken");
    // The holder hands the run to the other account's device.
    let handed = Signed::sign(
        RunLease {
            holder: Some(other.device),
            epoch: 2,
            previous: taken.digest(),
            ..taken.body.clone()
        },
        world.devices[0].keys.signing(),
    );
    conflicts(&world, 0, &handed, &taken).await;
    // Once the lease lapsed, the other account's device can't take it,
    // under either account, and the refusal shows it nothing.
    world.store.clock().advance(Duration::from_secs(61));
    for account in [world.account, other_account] {
        let takeover = Signed::sign(
            RunLease {
                account,
                holder: Some(other.device),
                epoch: 2,
                previous: taken.digest(),
                signer: other.device,
                ..taken.body.clone()
            },
            other_keys.signing(),
        );
        let refused = refusal(
            world
                .store
                .put_lease(other, world.workspace, lease, takeover)
                .await,
        );
        assert_eq!(refused.code, "lease_conflict");
        assert_eq!(refused.detail, None);
    }
    // Nor does it read the lease.
    assert_eq!(
        refusal(world.store.read_lease(other, world.workspace, lease).await).code,
        "not_found"
    );
}

/// A device of another account that shares the workspace takes leases of
/// its own under the same IDs, and neither account's leases block,
/// change or show the other's.
pub async fn another_accounts_leases_stand_apart<B: Backend>(store: Store<B>) {
    let mut world = World::new(store, 1).await;
    let (other_account, other_device) = member(&mut world).await;
    let (other_keys, other) = (other_device.keys, other_device.session);
    let theirs = |lease: Id| {
        Signed::sign(
            RunLease {
                workspace: world.workspace,
                lease,
                account: other_account,
                epoch: 1,
                holder: Some(other.device),
                previous: Digest::ZERO,
                ttl: LEASE_TTL,
                state: LeaseState::Held,
                signer: other.device,
            },
            other_keys.signing(),
        )
    };
    // The other account takes a lease first, as a member that read a
    // trigger's key could: this account still takes its own.
    let lease = lease_of(&world, "orb-run_01");
    let squatted = theirs(lease);
    world
        .store
        .put_lease(other, world.workspace, lease, squatted.clone())
        .await
        .expect("the other account's lease");
    let mine = first(&world, lease, 0);
    put(&world, 0, &mine).await.expect("this account's lease");
    // Each reads only its own.
    let read = |session| world.store.read_lease(session, world.workspace, lease);
    assert_eq!(read(world.devices[0].session).await.unwrap().record.0, mine);
    assert_eq!(read(other).await.unwrap().record.0, squatted);
}

/// Of 20 devices of one account that race to take one lease at once,
/// exactly one wins, and the others get `lease_conflict` carrying its
/// record.
pub async fn one_winner<B: Backend>(store: Store<B>) {
    let world = Arc::new(World::new(store, 20).await);
    let lease = lease_of(&world, "orb-run_01");
    let mut racers = Vec::new();
    for device in 0..20 {
        let world = world.clone();
        racers.push(tokio::spawn(async move {
            let record = first(&world, lease, device);
            (device, put(&world, device, &record).await)
        }));
    }
    let mut winners = Vec::new();
    let mut details = Vec::new();
    for racer in racers {
        let (device, result) = racer.await.expect("joined");
        match result {
            Ok(()) => winners.push(device),
            Err(crate::Error::Refused(refusal)) => {
                assert_eq!(refusal.code, "lease_conflict", "{refusal:?}");
                details.push(refusal.detail.expect("the winner's record"));
            }
            Err(other) => panic!("{other:?}"),
        }
    }
    assert_eq!(winners.len(), 1, "exactly one device wins");
    let held = current(&world, 0, lease).await;
    assert_eq!(held, first(&world, lease, winners[0]));
    assert!(details.iter().all(|detail| *detail == held.to_bytes()));
}

/// Expiry follows the server's clock: a record carries no time, so a
/// device whose clock runs 10 minutes fast takes a held lease only once
/// the server's clock passed its last write plus its `ttl`.
pub async fn server_clock_decides<B: Backend>(store: Store<B>) {
    let world = World::new(store, 2).await;
    let lease = lease_of(&world, "orb-run_01");
    let taken = record(
        &world,
        lease,
        0,
        1,
        Some(0),
        LeaseState::Held,
        Digest::ZERO,
        60,
    );
    put(&world, 0, &taken).await.expect("taken");
    let takeover = record(
        &world,
        lease,
        1,
        2,
        Some(1),
        LeaseState::Held,
        taken.digest(),
        LEASE_TTL,
    );
    // The fast device thinks 10 minutes passed; the server knows they
    // didn't.
    conflicts(&world, 1, &takeover, &taken).await;
    world.store.clock().advance(Duration::from_secs(50));
    conflicts(&world, 1, &takeover, &taken).await;
    // A renewal moves the last write forward.
    let renewed = record(
        &world,
        lease,
        0,
        1,
        Some(0),
        LeaseState::Held,
        taken.digest(),
        60,
    );
    put(&world, 0, &renewed).await.expect("renewed");
    world.store.clock().advance(Duration::from_secs(50));
    let takeover = record(
        &world,
        lease,
        1,
        2,
        Some(1),
        LeaseState::Held,
        renewed.digest(),
        LEASE_TTL,
    );
    conflicts(&world, 1, &takeover, &renewed).await;
    world.store.clock().advance(Duration::from_secs(11));
    put(&world, 1, &takeover)
        .await
        .expect("the lease lapsed by the server's clock");
}

/// A move request from any device of the account reaches the lease, the
/// latest one stays, a renewal keeps it and a new epoch drops it; a
/// request at another epoch, to another account's device or for a closed
/// lease is refused.
pub async fn move_requests_and_reads_stay_with_the_account<B: Backend>(store: Store<B>) {
    let mut world = World::new(store, 3).await;
    let other = member(&mut world).await.1.session;
    let lease = lease_of(&world, "orb-run_01");
    let taken = first(&world, lease, 0);
    put(&world, 0, &taken).await.expect("taken");
    let ask = |signer: usize, epoch: u64, to: Id| {
        Signed::sign(
            LeaseRequest {
                workspace: world.workspace,
                lease,
                epoch,
                to,
                signer: world.devices[signer].id(),
            },
            world.devices[signer].keys.signing(),
        )
    };
    let store = world.store.clone();
    let session = |device: usize| world.devices[device].session;
    let to_two = ask(1, 1, world.devices[2].id());
    store
        .request_lease_move(session(1), world.workspace, lease, to_two.clone())
        .await
        .expect("a request");
    let to_one = ask(2, 1, world.devices[1].id());
    store
        .request_lease_move(session(2), world.workspace, lease, to_one.clone())
        .await
        .expect("a later request");
    let read = store
        .read_lease(session(0), world.workspace, lease)
        .await
        .expect("read");
    assert_eq!(read.record.0, taken);
    assert_eq!(
        read.request.map(|r| r.0),
        Some(to_one.clone()),
        "the latest stays"
    );
    let renewed = record(
        &world,
        lease,
        0,
        1,
        Some(0),
        LeaseState::Held,
        taken.digest(),
        LEASE_TTL,
    );
    put(&world, 0, &renewed).await.expect("renewed");
    let read = store
        .read_lease(session(1), world.workspace, lease)
        .await
        .expect("read");
    assert_eq!(
        read.request.map(|r| r.0),
        Some(to_one),
        "a renewal keeps it"
    );

    let refused = refusal(
        store
            .request_lease_move(
                session(1),
                world.workspace,
                lease,
                ask(1, 2, world.devices[2].id()),
            )
            .await,
    );
    assert_eq!(refused.code, "lease_conflict");
    assert_eq!(refused.detail.as_deref(), Some(&renewed.to_bytes()[..]));
    assert_eq!(
        refusal(
            store
                .request_lease_move(session(1), world.workspace, lease, ask(1, 1, other.device))
                .await
        )
        .code,
        "bad_request"
    );
    assert_eq!(
        refusal(
            store
                .request_lease_move(
                    other,
                    world.workspace,
                    lease,
                    ask(1, 1, world.devices[2].id())
                )
                .await
        )
        .code,
        "forbidden",
        "a device sends only requests it signs"
    );

    let handed = record(
        &world,
        lease,
        0,
        2,
        Some(1),
        LeaseState::Held,
        renewed.digest(),
        LEASE_TTL,
    );
    put(&world, 0, &handed).await.expect("handed over");
    let read = store
        .read_lease(session(2), world.workspace, lease)
        .await
        .expect("read");
    assert_eq!(read.request, None, "a new epoch drops the request");
    let closed = record(
        &world,
        lease,
        1,
        3,
        None,
        LeaseState::Closed,
        handed.digest(),
        LEASE_TTL,
    );
    put(&world, 1, &closed).await.expect("closed");
    let refused = refusal(
        store
            .request_lease_move(
                session(2),
                world.workspace,
                lease,
                ask(2, 3, world.devices[0].id()),
            )
            .await,
    );
    assert_eq!(refused.code, "lease_conflict");
    assert_eq!(
        refusal(
            store
                .read_lease(
                    session(0),
                    world.workspace,
                    lease_of(&world, "orb-run_unknown")
                )
                .await
        )
        .code,
        "not_found"
    );
}

/// An account holds at most 256 leases that aren't closed; closing one
/// makes room.
pub async fn an_account_holds_256_active_leases<B: Backend>(store: Store<B>) {
    let world = World::new(store, 1).await;
    let mut taken = Vec::new();
    for run in 0..MAX_ACTIVE_LEASES {
        let record = first(&world, lease_of(&world, &format!("orb-run_{run}")), 0);
        put(&world, 0, &record).await.expect("under the limit");
        taken.push(record);
    }
    let over = first(&world, lease_of(&world, "orb-run_over"), 0);
    assert_eq!(refusal(put(&world, 0, &over).await).code, "lease_limit");
    let closed = record(
        &world,
        taken[0].body.lease,
        0,
        2,
        None,
        LeaseState::Closed,
        taken[0].digest(),
        LEASE_TTL,
    );
    put(&world, 0, &closed).await.expect("closed");
    put(&world, 0, &over).await.expect("room again");
}

/// The maintenance pass deletes a closed lease a day after its last write,
/// and nothing else.
pub async fn closed_leases_go_after_a_day<B: Backend>(store: Store<B>) {
    let world = World::new(store, 1).await;
    let ended = lease_of(&world, "orb-run_ended");
    let taken = first(&world, ended, 0);
    put(&world, 0, &taken).await.expect("taken");
    let closed = record(
        &world,
        ended,
        0,
        2,
        None,
        LeaseState::Closed,
        taken.digest(),
        LEASE_TTL,
    );
    put(&world, 0, &closed).await.expect("closed");
    let waiting = lease_of(&world, "orb-run_waiting");
    let held = first(&world, waiting, 0);
    put(&world, 0, &held).await.expect("taken");
    let released = record(
        &world,
        waiting,
        0,
        2,
        None,
        LeaseState::Released,
        held.digest(),
        LEASE_TTL,
    );
    put(&world, 0, &released).await.expect("released");
    let store = world.store.clone();
    store.delete_expired().await.expect("swept");
    assert_eq!(current(&world, 0, ended).await, closed);
    store.clock().advance(Duration::from_secs(86_400));
    store.delete_expired().await.expect("swept");
    assert_eq!(
        refusal(
            store
                .read_lease(world.devices[0].session, world.workspace, ended)
                .await
        )
        .code,
        "not_found"
    );
    assert_eq!(current(&world, 0, waiting).await, released);
}

/// Each accepted record and move request reaches the account's devices
/// connected to the workspace as a `lease` frame, the writer's included,
/// and never another account's.
pub async fn lease_frames_reach_the_accounts_devices<B: Backend>(store: Store<B>) {
    let mut world = World::new(store, 2).await;
    let other = member(&mut world).await.1.session;
    let store = world.store.clone();
    let w = world.workspace;
    let sessions = [world.devices[0].session, world.devices[1].session, other];
    let mut watches = Vec::new();
    for session in sessions {
        watches.push(store.realtime_watch(session, w).await.expect("watch"));
    }
    let lease = lease_of(&world, "orb-run_01");
    let taken = first(&world, lease, 0);
    put(&world, 0, &taken).await.expect("taken");
    let leases = |frames: Vec<Frame>| -> Vec<LeaseFrame> {
        frames
            .into_iter()
            .filter_map(|frame| match frame {
                Frame::Lease { lease } => Some(lease),
                _ => None,
            })
            .collect()
    };
    for (index, session) in sessions.into_iter().enumerate() {
        let frames = store
            .realtime_frames(session, w, &mut watches[index])
            .await
            .expect("frames");
        let got = leases(frames);
        if index < 2 {
            assert_eq!(
                got,
                [LeaseFrame::Record {
                    record: taken.clone()
                }]
            );
        } else {
            assert!(got.is_empty(), "another account hears nothing");
        }
    }
    let request = Signed::sign(
        LeaseRequest {
            workspace: w,
            lease,
            epoch: 1,
            to: world.devices[1].id(),
            signer: world.devices[1].id(),
        },
        world.devices[1].keys.signing(),
    );
    store
        .request_lease_move(sessions[1], w, lease, request.clone())
        .await
        .expect("asked");
    let frames = store
        .realtime_frames(sessions[0], w, &mut watches[0])
        .await
        .expect("frames");
    assert_eq!(leases(frames), [LeaseFrame::Request { request }]);
    let frames = store
        .realtime_frames(sessions[2], w, &mut watches[2])
        .await
        .expect("frames");
    assert!(leases(frames).is_empty());
    let frame = Frame::Lease {
        lease: LeaseFrame::Record { record: taken },
    };
    assert_eq!(
        Frame::from_bytes(&frame.to_bytes()).expect("decodes"),
        frame
    );
}
