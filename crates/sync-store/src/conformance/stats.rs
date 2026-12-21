//! Aggregate server counts (§29): exact totals with no identifiers.

use sync_protocol::types::Id;

use super::{World, account, creation};
use crate::{
    AccountPlanRow, Backend, PlanStateCount, RemovedBy, ServerStats, Session, Store,
    SubscriptionState, WriteTxn,
};

/// An empty store reports zeros, and a populated store reports exact
/// aggregate counts for accounts, workspaces, unremoved sessions,
/// account activity in the current and previous months, and subscriptions
/// grouped by plan and state, with no identifiers in the serialized form.
pub async fn server_stats_counts_aggregates_without_identifiers<B: Backend>(store: Store<B>) {
    let current_month = 24_323;
    let empty = store
        .server_stats(current_month)
        .await
        .expect("empty stats");
    assert_eq!(
        empty,
        ServerStats {
            accounts: 0,
            workspaces: 0,
            active_device_sessions: 0,
            active_accounts_with_session: 0,
            active_accounts_this_month: 0,
            active_accounts_last_month: 0,
            subscriptions: Vec::new(),
        }
    );

    // First account with 2 devices and 1 workspace.
    let world = World::new(store, 2).await;
    let first_account = world.account;
    let first_device = world.devices[0].id();
    let first_second_device = world.devices[1].id();
    let first_workspace = world.workspace;

    // Second account with 1 device and 1 workspace.
    let (second_account, second_keys, second_links) = account(1);
    let second_device = second_keys[0].device();
    let second_session = Session {
        account: second_account,
        device: second_device,
        recovery: None,
    };
    world
        .store
        .append_account_links(second_links.clone())
        .await
        .expect("second chain");
    world
        .store
        .create_session([0x42; 32], second_session)
        .await
        .expect("second session");
    let (ws_body, ws_genesis, _) = creation(
        &second_keys[0],
        &second_links,
        &[second_keys[0].card(second_account)],
    );
    let second_workspace = ws_genesis.body.workspace;
    world
        .store
        .create_workspace(second_session, ws_body)
        .await
        .expect("second workspace");

    // Third account with a session that gets removed, so it counts toward
    // `accounts` but not toward active sessions.
    let (third_account, third_keys, third_links) = account(1);
    let third_device = third_keys[0].device();
    let third_genesis = third_links[0].digest();
    world
        .store
        .append_account_links(third_links)
        .await
        .expect("third chain");
    world
        .store
        .create_session(
            [0x43; 32],
            Session {
                account: third_account,
                device: third_device,
                recovery: None,
            },
        )
        .await
        .expect("third session");

    let plan_for = |plan: &str, state: SubscriptionState, sub: &str| AccountPlanRow {
        provider: "polar".into(),
        customer: format!("cus-{sub}"),
        subscription: format!("sub-{sub}"),
        plan: plan.into(),
        state,
        changed_at: 1,
        ..AccountPlanRow::default()
    };
    let p1 = plan_for("plus_year", SubscriptionState::Active, "1");
    let p2 = plan_for("plus_year", SubscriptionState::Active, "2");
    let p3 = plan_for("standard_month", SubscriptionState::Ended, "3");

    // Mark third account's session as removed, seed activity across
    // current, previous, and older months, and seed subscriptions.
    world
        .store
        .backend()
        .write(Box::new(move |txn: &mut B::Write| {
            Box::pin(async move {
                txn.remove_sessions(
                    third_account,
                    &[third_device],
                    RemovedBy {
                        genesis: third_genesis,
                        seqno: 1,
                    },
                )
                .await?;
                txn.note_activity(first_account, current_month).await?;
                txn.note_activity(second_account, current_month - 1).await?;
                txn.note_activity(third_account, current_month - 2).await?;
                txn.put_account_plan(first_account, &p1).await?;
                txn.put_account_plan(second_account, &p2).await?;
                txn.put_account_plan(third_account, &p3).await
            })
        }))
        .await
        .expect("seed stats rows");

    let stats = world
        .store
        .server_stats(current_month)
        .await
        .expect("populated stats");
    assert_eq!(
        stats,
        ServerStats {
            accounts: 3,
            workspaces: 2,
            // Two devices on first account + one device on second account.
            // Third account's session was removed.
            active_device_sessions: 3,
            active_accounts_with_session: 2,
            active_accounts_this_month: 1,
            active_accounts_last_month: 1,
            subscriptions: vec![
                PlanStateCount {
                    plan: "plus_year".into(),
                    state: SubscriptionState::Active,
                    count: 2,
                },
                PlanStateCount {
                    plan: "standard_month".into(),
                    state: SubscriptionState::Ended,
                    count: 1,
                },
            ],
        }
    );

    // Month 0 saturates cleanly without underflowing.
    let zero = world.store.server_stats(0).await.expect("month 0 stats");
    assert_eq!(zero.active_accounts_this_month, 0);
    assert_eq!(zero.active_accounts_last_month, 0);

    // JSON holds only aggregate fields and no IDs.
    let json = serde_json::to_string(&stats).expect("json");
    let forbidden: [Id; 8] = [
        first_account,
        second_account,
        third_account,
        first_workspace,
        second_workspace,
        first_device,
        first_second_device,
        second_device,
    ];
    for id in forbidden {
        assert!(!json.contains(&id.to_base64url()));
        assert!(!json.contains(&sync_protocol::types::to_hex(&id.0)));
    }
    assert!(!json.contains(&third_device.to_base64url()));
    assert!(!json.contains(&sync_protocol::types::to_hex(&third_device.0)));
}
