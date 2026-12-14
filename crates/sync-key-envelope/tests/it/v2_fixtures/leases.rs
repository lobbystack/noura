//! `sync-v2-leases.json`: run leases (§34).

use serde_json::{Value, json};
use sync_protocol::codec::{Encode, Nested};
use sync_protocol::messages::Frame;
use sync_protocol::records::{
    LeaseBody, LeaseFrame, LeaseRequest, LeaseRequestBody, LeaseResponse, LeaseState, RunLease,
    Signed, Transition, forked, lease_id, transition,
};
use sync_protocol::types::{Digest, to_hex};

use super::common::{Actor, Fixture, Shape};
use super::world::{World, world};

/// The run every record names.
const RUN: &str = "orb-run_01jd8x3k9q2m7v4c6b1n0p5r8z";

/// A record of the run's lease written by `signer`.
fn record(
    w: &World,
    signer: &Actor,
    epoch: u64,
    holder: Option<&Actor>,
    state: LeaseState,
    previous: Digest,
    ttl: u32,
) -> Signed<RunLease> {
    Signed::sign(
        RunLease {
            workspace: w.workspace,
            lease: lease_id(&w.workspace, RUN),
            account: signer.account,
            epoch,
            holder: holder.map(Actor::device),
            previous,
            ttl,
            state,
            signer: signer.device(),
        },
        signer.keys.signing(),
    )
}

/// A transition case: whether `next` follows `current`.
fn step(
    name: &str,
    current: Option<&Signed<RunLease>>,
    lapsed: bool,
    next: &Signed<RunLease>,
) -> Value {
    let expect = transition(current, lapsed, &next.body).map(|step| match step {
        Transition::First => "first",
        Transition::Renewal => "renewal",
        Transition::HandOver => "hand_over",
        Transition::Takeover => "takeover",
    });
    json!({
        "kind": "lease_transition",
        "name": name,
        "current": current.map(|record| to_hex(&record.to_bytes())),
        "lapsed": lapsed,
        "next": to_hex(&next.body.to_bytes()),
        "expect": expect,
    })
}

pub fn fixture() -> Fixture {
    let w = world();
    let laptop = &w.alice_laptop;
    let phone = &w.alice_phone;
    let bob = &w.bob_laptop;
    let mut f = Fixture::new(
        "sync-v2-leases.json",
        "Run leases (sync-v2.md §34): the lease ID, the signed record in each state, the move request, the route bodies and the realtime frame, records that fail to decode, the four transitions the server accepts and the records it refuses, forks, and a record that fails with any changed byte.",
    );
    f.case(json!({
        "kind": "lease_id",
        "name": "lease_id",
        "workspace": w.workspace.to_hex(),
        "run": RUN,
        "expect": lease_id(&w.workspace, RUN).to_hex(),
    }));

    let first = record(
        &w,
        laptop,
        1,
        Some(laptop),
        LeaseState::Held,
        Digest::ZERO,
        60,
    );
    let renewal = record(
        &w,
        laptop,
        1,
        Some(laptop),
        LeaseState::Held,
        first.digest(),
        60,
    );
    let handed = record(
        &w,
        laptop,
        2,
        Some(phone),
        LeaseState::Held,
        renewal.digest(),
        60,
    );
    let released = record(
        &w,
        phone,
        3,
        None,
        LeaseState::Released,
        handed.digest(),
        60,
    );
    let taken = record(
        &w,
        laptop,
        4,
        Some(laptop),
        LeaseState::Held,
        released.digest(),
        120,
    );
    let closed = record(&w, laptop, 5, None, LeaseState::Closed, taken.digest(), 60);
    for (name, value, signer) in [
        ("lease_first", &first, laptop),
        ("lease_renewal", &renewal, laptop),
        ("lease_hand_over", &handed, laptop),
        ("lease_released", &released, phone),
        ("lease_takeover", &taken, laptop),
        ("lease_closed", &closed, laptop),
    ] {
        f.accept_signed(name, "run_lease", value, signer);
    }

    // Records that break a field's rule.
    let bytes = first.body.to_bytes();
    let tag = 3 + "noura.run.lease".len();
    let epoch_at = tag + 16 * 3;
    let holder_at = epoch_at + 8;
    let ttl_at = holder_at + 1 + 16 + 32;
    let state_at = ttl_at + 4;
    let mut epoch_0 = bytes.clone();
    epoch_0[epoch_at..epoch_at + 8].copy_from_slice(&0u64.to_be_bytes());
    let mut ttl_0 = bytes.clone();
    ttl_0[ttl_at..ttl_at + 4].copy_from_slice(&0u32.to_be_bytes());
    let mut ttl_121 = bytes.clone();
    ttl_121[ttl_at..ttl_at + 4].copy_from_slice(&121u32.to_be_bytes());
    let mut released_with_holder = bytes.clone();
    released_with_holder[state_at] = LeaseState::Released.code();
    let mut state_4 = bytes.clone();
    state_4[state_at] = 4;
    let held_without_holder = {
        let mut body = released.body.clone();
        body.state = LeaseState::Held;
        body.to_bytes()
    };
    for (name, value, kind) in [
        ("lease_epoch_0", epoch_0, "out_of_range"),
        ("lease_ttl_0", ttl_0, "out_of_range"),
        ("lease_ttl_121", ttl_121, "out_of_range"),
        (
            "lease_released_with_a_holder",
            released_with_holder,
            "out_of_range",
        ),
        (
            "lease_held_without_a_holder",
            held_without_holder,
            "out_of_range",
        ),
        ("lease_state_4", state_4, "unknown_value"),
    ] {
        f.reject(name, "run_lease_body", &value, json!({"decode": kind}));
    }

    let request = Signed::sign(
        LeaseRequest {
            workspace: w.workspace,
            lease: lease_id(&w.workspace, RUN),
            epoch: 1,
            to: phone.device(),
            signer: phone.device(),
        },
        phone.keys.signing(),
    );
    f.accept_signed("lease_request", "lease_request", &request, phone);
    f.accept(
        "lease_body",
        "lease_body",
        &LeaseBody {
            record: Nested(first.clone()),
        },
        None,
        Shape::Body,
    );
    f.accept(
        "lease_request_body",
        "lease_request_body",
        &LeaseRequestBody {
            request: Nested(request.clone()),
        },
        None,
        Shape::Body,
    );
    f.accept(
        "lease_response",
        "lease_response",
        &LeaseResponse {
            record: Nested(renewal.clone()),
            request: Some(Nested(request.clone())),
        },
        None,
        Shape::Body,
    );
    f.accept(
        "frame_lease_record",
        "frame",
        &Frame::Lease {
            lease: LeaseFrame::Record {
                record: handed.clone(),
            },
        },
        None,
        Shape::Body,
    );
    f.accept(
        "frame_lease_request",
        "frame",
        &Frame::Lease {
            lease: LeaseFrame::Request {
                request: request.clone(),
            },
        },
        None,
        Shape::Body,
    );

    // The transitions the server accepts, and the records it refuses.
    f.case(step("first_record", None, false, &first));
    f.case(step("renewal_by_the_holder", Some(&first), false, &renewal));
    f.case(step(
        "hand_over_by_the_holder",
        Some(&renewal),
        false,
        &handed,
    ));
    f.case(step(
        "release_by_the_holder",
        Some(&handed),
        false,
        &released,
    ));
    f.case(step(
        "takeover_of_a_released_lease",
        Some(&released),
        false,
        &taken,
    ));
    f.case(step("close_by_the_holder", Some(&taken), false, &closed));
    let expired = record(
        &w,
        phone,
        2,
        Some(phone),
        LeaseState::Held,
        renewal.digest(),
        60,
    );
    f.case(step(
        "takeover_after_expiry",
        Some(&renewal),
        true,
        &expired,
    ));
    f.case(step(
        "takeover_before_expiry",
        Some(&renewal),
        false,
        &expired,
    ));
    let stale = record(
        &w,
        laptop,
        1,
        Some(laptop),
        LeaseState::Held,
        first.digest(),
        30,
    );
    f.case(step("stale_previous", Some(&renewal), false, &stale));
    let not_holder = record(
        &w,
        phone,
        1,
        Some(laptop),
        LeaseState::Held,
        first.digest(),
        60,
    );
    f.case(step(
        "renewal_by_another_device",
        Some(&first),
        false,
        &not_holder,
    ));
    let skipped = record(
        &w,
        laptop,
        3,
        Some(phone),
        LeaseState::Held,
        first.digest(),
        60,
    );
    f.case(step("epoch_that_skips", Some(&first), false, &skipped));
    let second_first = record(
        &w,
        laptop,
        2,
        Some(laptop),
        LeaseState::Held,
        Digest::ZERO,
        60,
    );
    f.case(step("first_record_at_epoch_2", None, false, &second_first));
    let other_account = record(
        &w,
        bob,
        2,
        Some(bob),
        LeaseState::Held,
        renewal.digest(),
        60,
    );
    f.case(step(
        "another_account",
        Some(&renewal),
        true,
        &other_account,
    ));
    let after_close = record(
        &w,
        laptop,
        6,
        Some(laptop),
        LeaseState::Held,
        closed.digest(),
        60,
    );
    f.case(step("after_close", Some(&closed), true, &after_close));

    // Two records at one epoch that disagree on the holder fork the lease;
    // a renewal doesn't.
    let fork = record(
        &w,
        phone,
        2,
        Some(laptop),
        LeaseState::Held,
        renewal.digest(),
        60,
    );
    for (name, ours, theirs) in [
        ("two_holders_at_one_epoch", &handed, &fork),
        ("a_renewal", &first, &renewal),
        ("another_epoch", &handed, &released),
    ] {
        f.case(json!({
            "kind": "lease_forked",
            "name": name,
            "ours": to_hex(&ours.body.to_bytes()),
            "theirs": to_hex(&theirs.body.to_bytes()),
            "expect": forked(&ours.body, &theirs.body),
        }));
    }

    // Any changed byte fails: to decode, or to verify.
    f.case(json!({
        "kind": "lease_every_byte",
        "name": "lease_first",
        "record": to_hex(&first.to_bytes()),
        "signing_public": laptop.keys.signing().public().to_hex(),
        "expect": "fails",
    }));
    f
}
