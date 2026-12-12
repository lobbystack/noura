//! What SQLite mode adds to the conformance suite (§15): write-ahead
//! logging with fully synchronous commits, one writer that commits queued
//! pushes in groups and checkpoints the log itself, pulls that hold no
//! read transaction while they wait, and migration 0014, which numbers
//! each owner's workspaces by the chain head their genesis records.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions, Connection};
use sync_protocol::codec::List;
use sync_protocol::messages::{PullCursor, PullRequest};
use sync_protocol::types::Digest;
use sync_store::conformance::{World, creation, workspace_order, workspaces_created_in_turn};
use sync_store::{INITIAL_RESTORE_GENERATION, Store};
use sync_store_sqlite::{DATABASE_FILE, SqliteBackend};

async fn open() -> (Store<SqliteBackend>, PathBuf, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("temporary directory");
    let path = dir.path().join(DATABASE_FILE);
    sync_store_sqlite::migrate(&path).await.expect("migrated");
    sync_store_sqlite::store_secret_check(&path, [1; 32], INITIAL_RESTORE_GENERATION)
        .await
        .expect("secret check");
    let store = Store::open(SqliteBackend::open(&path).await.expect("opened"))
        .await
        .expect("store");
    (store, path, dir)
}

fn wal_size(path: &Path) -> u64 {
    let wal = PathBuf::from(format!("{}-wal", path.display()));
    std::fs::metadata(wal).map_or(0, |m| m.len())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn connections_log_ahead_and_commit_fully_synchronously() {
    let (store, _, _dir) = open().await;
    let settings = store.backend().settings().await.expect("settings");
    assert_eq!(settings.journal_mode, "wal");
    assert_eq!(settings.synchronous, 2, "FULL");
    assert_eq!(settings.wal_autocheckpoint, 0, "the writer checkpoints");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn queued_pushes_commit_together_with_a_savepoint_each() {
    let (store, _, _dir) = open().await;
    let world = Arc::new(World::new(store, 12).await);
    let before = world.store.backend().writer_counts();
    let mut tasks = Vec::new();
    for device in 0..12 {
        let world = world.clone();
        tasks.push(tokio::spawn(async move {
            let mut previous = Digest::ZERO;
            for counter in 1..=10u64 {
                let good = world.op(device, |op| {
                    op.counter = counter;
                    op.previous = previous;
                });
                // Every device's third push carries a record that fails
                // after a good one; that push commits nothing.
                if counter % 3 == 0 {
                    let bad = world.op(device, |op| {
                        op.counter = counter + 1;
                        op.previous = good.digest();
                        op.epoch = 9;
                    });
                    world
                        .push(device, &[good.clone(), bad])
                        .await
                        .expect_err("the failing record rolls its push back");
                }
                world
                    .push(device, std::slice::from_ref(&good))
                    .await
                    .expect("committed");
                previous = good.digest();
            }
        }));
    }
    for task in tasks {
        task.await.expect("finished");
    }
    let after = world.store.backend().writer_counts();
    let jobs = after.jobs - before.jobs;
    let transactions = after.transactions - before.transactions;
    assert_eq!(jobs, 12 * 13, "every push went through the one writer");
    assert!(
        transactions < jobs,
        "{jobs} pushes in {transactions} transactions: queued pushes commit in groups"
    );
    // Each device's ten good records committed, and none of the failures.
    let page = world.pull(0, 0).await;
    assert_eq!(page.head, 2 + 12 * 10);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_writer_keeps_the_write_ahead_log_bounded() {
    let (store, path, _dir) = open().await;
    let world = World::new(store, 1).await;
    let mut previous = Digest::ZERO;
    for counter in 1..=400u64 {
        let op = world.op(0, |op| {
            op.counter = counter;
            op.previous = previous;
            op.rid = sync_protocol::types::Id([7; 16]);
            op.supersedes = if counter == 1 {
                Default::default()
            } else {
                sync_protocol::codec::Sorted::new(vec![sync_protocol::records::Cover {
                    device: world.devices[0].id(),
                    counter: counter - 1,
                }])
                .expect("sorted")
            };
        });
        previous = op.digest();
        world.push(0, &[op]).await.expect("pushed");
    }
    let size = wal_size(&path);
    assert!(
        size < 512 * 1024,
        "400 commits left a {size}-byte write-ahead log"
    );
    // One client waits for each answer, so no write of its own ever queued
    // behind another and each commit got its checkpoint. The writer answers
    // before it checkpoints, so it finishes its queue first.
    world.store.backend().close().await;
    let counts = world.store.backend().writer_counts();
    assert_eq!(
        counts.checkpoints, counts.transactions,
        "a checkpoint followed each commit"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_waiting_pull_holds_no_read_transaction() {
    let (store, path, _dir) = open().await;
    let world = Arc::new(World::new(store, 1).await);
    world.push(0, &[world.op(0, |_| {})]).await.expect("pushed");
    let waiting = {
        let world = world.clone();
        tokio::spawn(async move {
            world
                .store
                .pull(
                    world.devices[0].session,
                    world.workspace,
                    PullRequest {
                        cursors: List(vec![PullCursor {
                            domain: world.domain,
                            after: 3,
                        }]),
                        wait_seconds: 4,
                    },
                )
                .await
                .expect("pull")
        })
    };
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!waiting.is_finished(), "the pull waits");
    // A truncating checkpoint resets the log only when no reader holds a
    // snapshot in it.
    let mut connection = SqliteConnectOptions::new()
        .filename(&path)
        .busy_timeout(Duration::from_secs(1))
        .connect()
        .await
        .expect("connects");
    let (busy, _, _): (i64, i64, i64) = sqlx::query_as("PRAGMA wal_checkpoint(TRUNCATE)")
        .fetch_one(&mut connection)
        .await
        .expect("checkpoint");
    connection.close().await.expect("closed");
    assert_eq!(busy, 0, "no read transaction stays open while a pull waits");
    assert_eq!(wal_size(&path), 0);
    let response = waiting.await.expect("the pull returns");
    assert!(response.pages[0].entries.is_empty());
}

/// The tables the expiry sweep deletes from (§26).
const SWEPT: [&str; 10] = [
    "reset_codes",
    "magic_links",
    "pending_passkeys",
    "ceremonies",
    "challenges",
    "approval_requests",
    "approval_offers",
    "device_grants",
    "invitations",
    "ended_invitations",
];

/// The expiry sweep, every 10 seconds, finds the rows past their expiry
/// through an index on each table, rather than reading every row.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_expiry_sweep_finds_expired_rows_through_an_index() {
    let (_store, path, _dir) = open().await;
    let mut connection = SqliteConnectOptions::new()
        .filename(&path)
        .connect()
        .await
        .expect("connects");
    for table in SWEPT {
        // The table names are this file's constants.
        let plan: Vec<(i64, i64, i64, String)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "EXPLAIN QUERY PLAN DELETE FROM {table} WHERE expires_at <= ?1"
        )))
        .bind(0_i64)
        .fetch_all(&mut connection)
        .await
        .expect("a plan");
        let steps: Vec<&str> = plan.iter().map(|step| step.3.as_str()).collect();
        assert!(
            steps
                .iter()
                .all(|step| step.starts_with("SEARCH") && step.contains("(expires_at<?)")),
            "{table}: {steps:?}"
        );
    }
    connection.close().await.expect("closed");
}

/// Sets each of `workspaces`' ordinals to its place in the list, from 1.
async fn number(connection: &mut sqlx::SqliteConnection, workspaces: &[sync_protocol::types::Id]) {
    for (index, workspace) in workspaces.iter().enumerate() {
        sqlx::query("UPDATE workspaces SET ordinal = ?1 WHERE workspace = ?2")
            .bind(index as i64 + 1)
            .bind(&workspace.0[..])
            .execute(&mut *connection)
            .await
            .expect("numbered");
    }
}

const ORDER_MIGRATION: &str = include_str!("../../migrations/0014_workspace_order.sql");

/// Workspaces 0010 numbered in another order take their owner's creation
/// order from the chain head each genesis records; workspaces at one head
/// keep the order they had.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_order_migration_numbers_workspaces_by_the_head_their_genesis_records() {
    let (store, path, _dir) = open().await;
    let (world, created) = workspaces_created_in_turn(store, 4).await;
    // Another account creates two workspaces at one head.
    let other = World::on(world.store.clone(), 1).await;
    let card = other.devices[0].keys.card(other.account);
    let (body, genesis, _) = creation(&other.devices[0].keys, &other.links, &[card]);
    other
        .store
        .create_workspace(other.devices[0].session, body)
        .await
        .expect("created");
    let tied = vec![genesis.body.workspace, other.workspace];

    let mut connection = SqliteConnectOptions::new()
        .filename(&path)
        .connect()
        .await
        .expect("connected");
    let reversed: Vec<_> = created.iter().rev().copied().collect();
    number(&mut connection, &[reversed, tied.clone()].concat()).await;
    assert_ne!(workspace_order(&world.store, world.account).await, created);

    sqlx::raw_sql(ORDER_MIGRATION)
        .execute(&mut connection)
        .await
        .expect("migrated");
    assert_eq!(workspace_order(&world.store, world.account).await, created);
    assert_eq!(workspace_order(&other.store, other.account).await, tied);
}

/// Migration 0014 on 50,000 workspaces of 5,000 owners, timed. 0010's
/// backfill took 47 seconds on as many.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "a measurement; run it with --ignored"]
async fn the_order_migration_on_fifty_thousand_workspaces() {
    let (_store, path, _dir) = open().await;
    let mut connection = SqliteConnectOptions::new()
        .filename(&path)
        .connect()
        .await
        .expect("connected");
    sqlx::raw_sql(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 50000)
         INSERT INTO workspaces (workspace, owner, creation_digest, creation_response,
                                 policy_revision, policy_head, ordinal)
         SELECT unhex(printf('%032x', i)), unhex(printf('%032x', i % 5000)), zeroblob(32),
                zeroblob(0), 1, zeroblob(32), 50001 - i FROM n;
         INSERT INTO policy_changes (workspace, revision, digest, record)
         SELECT workspace, 1, zeroblob(32),
                CAST(randomblob(96) || owner || randomblob(32)
                    || unhex(printf('%016x', abs(random()) % 100))
                    || randomblob(120) AS BLOB)
         FROM workspaces;",
    )
    .execute(&mut connection)
    .await
    .expect("filled");
    let started = std::time::Instant::now();
    sqlx::raw_sql(ORDER_MIGRATION)
        .execute(&mut connection)
        .await
        .expect("migrated");
    eprintln!("0014 on 50,000 workspaces took {:?}", started.elapsed());
}
