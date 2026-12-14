//! What PostgreSQL mode adds to the conformance suite (§15): queued pushes
//! into one domain commit together with a savepoint each; pushes into
//! different workspaces, and into different domains of one workspace,
//! commit in parallel while a policy change waits; the policy lock writes
//! no row; no push holds or waits for the notification lock, or for a
//! connection that does; a push reads the state a policy change it waited
//! for left, whatever the database's default isolation; a pull waiting on
//! one instance wakes when another commits, and only then; a push of a new
//! record looks up no position in `operations`; a grouped job keeps its
//! locks only once its savepoint is released; a group reads the quota
//! pressure fresh; a statement error undoes only its job; a queued push
//! takes three round trips; an operation updates its head row once; and
//! migration 0014 numbers workspaces by the transaction that wrote their
//! genesis, or else by the chain head it records.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use sqlx::{Connection, PgConnection};
use sync_protocol::codec::List;
use sync_protocol::keys::{EpochParams, build_epoch};
use sync_protocol::live::LiveOp;
use sync_protocol::messages::{EntryRecord, PullCursor, PullRequest};
use sync_protocol::records::{OpClass, PolicyChange, PolicyKind, Signed};
use sync_protocol::types::{Digest, Id, Nonce, SecretKey};
use sync_store::conformance::{
    World, creation, head_of, manager, workspace_order, workspaces_created_in_turn,
};
use sync_store::{
    Backend, ChainHeadRow, CheckpointProgress, Error, INITIAL_RESTORE_GENERATION, LockPlan,
    OperationWrite, ReadTxn, Retention, Store, WriteGroup, WriteJob, WriteTxn,
};
use sync_store_postgres::testing::{Cluster, TestDatabase};
use sync_store_postgres::{CONNECTIONS, PgBackend};

fn tmp() -> &'static Path {
    Path::new(env!("CARGO_TARGET_TMPDIR"))
}

async fn migrated(cluster: &Arc<Cluster>) -> TestDatabase {
    let database = cluster.database().await;
    sync_store_postgres::migrate(&database.url)
        .await
        .expect("migrated");
    sync_store_postgres::store_secret_check(&database.url, [1; 32], INITIAL_RESTORE_GENERATION)
        .await
        .expect("secret check");
    database
}

async fn instance(url: &str) -> Store<PgBackend> {
    Store::open(PgBackend::open(url).await.expect("opened"))
        .await
        .expect("store")
}

/// The row versions of a workspace's row and key-sequence row.
async fn versions(connection: &mut PgConnection, workspace: &[u8]) -> (String, String) {
    sqlx::query_as(
        "SELECT w.xmin::text, k.xmin::text FROM workspaces w
         JOIN key_sequences k ON k.workspace = w.workspace WHERE w.workspace = $1",
    )
    .bind(workspace)
    .fetch_one(connection)
    .await
    .expect("the rows")
}

async fn open() -> (Store<PgBackend>, TestDatabase) {
    let database = migrated(&Cluster::shared(tmp())).await;
    (instance(&database.url).await, database)
}

/// A change that creates a restricted domain, which the world's account
/// manages, and the domain's epoch 1.
fn create_domain(
    world: &World<PgBackend>,
) -> (
    Id,
    Signed<PolicyChange>,
    Signed<sync_protocol::records::Epoch>,
) {
    let domain = Id::random().expect("random");
    let change = world.change(
        0,
        vec![head_of(&world.links)],
        PolicyKind::CreateDomain {
            domain,
            marker_rid: Id::random().expect("random"),
            access: manager(world.account),
        },
    );
    let creator = &world.devices[0];
    let epoch = Signed::sign(
        build_epoch(
            &EpochParams {
                workspace: world.workspace,
                domain,
                epoch: 1,
                previous: Digest::ZERO,
                policy_revision: change.body.revision,
                policy_head: change.digest(),
                rotating_device: creator.id(),
                recipients: std::collections::BTreeSet::from([creator.id()]),
            },
            &SecretKey::random().expect("random"),
            None,
            Nonce::ZERO,
        ),
        creator.keys.signing(),
    );
    (domain, change, epoch)
}

/// Adds a restricted domain with its epoch 1, which the world's account
/// manages.
async fn add_domain(world: &mut World<PgBackend>) -> Id {
    let (domain, change, epoch) = create_domain(world);
    let existing = vec![world.domain];
    world
        .inject_policy(change, existing, Some((domain, epoch)))
        .await;
    domain
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn queued_pushes_into_one_domain_commit_together_with_a_savepoint_each() {
    let (store, _database) = open().await;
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
    assert_eq!(jobs, 12 * 13, "every push ran");
    assert!(
        transactions < jobs,
        "{jobs} pushes in {transactions} transactions: queued pushes commit in groups"
    );
    let page = world.pull(0, 0).await;
    assert_eq!(page.head, 2 + 12 * 10, "the good records and no failed one");
}

/// A record above its device's chain head can't be a retry, so its push
/// looks nothing up by position. Until ANALYZE first reaches `operations`,
/// the planner costs every index on its workspace and domain alike and may
/// serve that lookup from a narrower one than `operations_by_position`,
/// which walks the domain's whole log under its head row on each push. The
/// scan counters show the lookup whichever plan the database picked.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_new_record_looks_up_no_position() {
    const PUSHES: i64 = 4;
    let (store, database) = open().await;
    let world = World::new(store, 1).await;
    let mut previous = Digest::ZERO;
    for counter in 1..=PUSHES as u64 {
        let op = world.op(0, |op| {
            op.counter = counter;
            op.previous = previous;
        });
        world
            .push(0, std::slice::from_ref(&op))
            .await
            .expect("pushed");
        previous = op.digest();
    }
    // A backend hands in its counters as it exits.
    world.store.backend().close().await;
    let mut connection = PgConnection::connect(&database.url)
        .await
        .expect("connected");
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let (inserted, scans): (i64, i64) = sqlx::query_as(
            "SELECT t.n_tup_ins, COALESCE(SUM(i.idx_scan), 0)::bigint
             FROM pg_stat_user_tables t
             LEFT JOIN pg_stat_user_indexes i ON i.relid = t.relid
               AND i.indexrelname <> 'operations_by_rid'
             WHERE t.relname = 'operations' GROUP BY t.n_tup_ins",
        )
        .fetch_one(&mut connection)
        .await
        .expect("the counters");
        if inserted == PUSHES {
            assert_eq!(scans, 0, "a push read `operations` by position");
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{inserted} inserts counted of {PUSHES}"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Whether another connection finds the head row of `domain` locked.
async fn head_row_locked(url: &str, workspace: Id, domain: Id) -> bool {
    let mut connection = PgConnection::connect(url).await.expect("connected");
    let locked =
        sqlx::query("SELECT 1 FROM domains WHERE workspace = $1 AND domain = $2 FOR UPDATE NOWAIT")
            .bind(&workspace.0[..])
            .bind(&domain.0[..])
            .fetch_optional(&mut connection)
            .await;
    match locked {
        Ok(_) => false,
        Err(sqlx::Error::Database(error)) if error.code().as_deref() == Some("55P03") => true,
        Err(error) => panic!("the probe failed: {error}"),
    }
}

/// A group's later jobs skip the lock statements only for locks a released
/// savepoint left with the transaction. On this one-thread runtime the
/// group's worker starts after all four jobs queued, so they share one
/// transaction.
#[tokio::test]
async fn a_rolled_back_job_leaves_the_next_one_no_locks() {
    type Job = WriteJob<<PgBackend as Backend>::Write, (bool, bool)>;
    let (store, database) = open().await;
    let world = World::new(store, 1).await;
    let (workspace, domain) = (world.workspace, world.domain);
    let plan = LockPlan {
        workspace: Some(workspace),
        domains: vec![domain],
        ..LockPlan::default()
    };
    let job = |lock: bool, keep: bool| -> Job {
        let (plan, url) = (plan.clone(), database.url.clone());
        Box::new(move |txn| {
            Box::pin(async move {
                let found = head_row_locked(&url, workspace, domain).await;
                if lock {
                    txn.lock(&plan).await?;
                }
                let held = head_row_locked(&url, workspace, domain).await;
                if keep {
                    Ok((found, held))
                } else {
                    Err(Error::internal(format!("rolled back, row held: {held}")))
                }
            })
        })
    };
    let backend = world.store.backend();
    let group = WriteGroup { workspace, domain };
    let before = backend.writer_counts();
    let (first, second, third, fourth) = tokio::join!(
        // Rolled back, so its locks go with its savepoint.
        backend.write_grouped(group, job(true, false)),
        // Found nothing locked; takes the locks and keeps them.
        backend.write_grouped(group, job(true, true)),
        // Plans the same locks, sends no statement, and rolls back.
        backend.write_grouped(group, job(true, false)),
        // The transaction still holds what the second job kept.
        backend.write_grouped(group, job(false, true)),
    );
    let after = backend.writer_counts();
    assert_eq!(after.transactions - before.transactions, 1, "one group");
    let held = "rolled back, row held: true";
    assert!(matches!(first, Err(Error::Internal(ref e)) if e == held));
    assert_eq!(second.expect("kept"), (false, true), "the row came back");
    assert!(matches!(third, Err(Error::Internal(ref e)) if e == held));
    assert_eq!(fourth.expect("kept"), (true, true), "the row stayed held");
    assert!(
        !head_row_locked(&database.url, workspace, domain).await,
        "the commit let go of the row"
    );
}

/// A group's jobs share the workspace's row, whose policy head the shared
/// policy lock keeps. Another transaction may clear the quota pressure with
/// no such lock, and the next push over the line has to count a crossing.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_group_reads_the_quota_pressure_fresh() {
    const QUOTA: u64 = 1_000_000;
    let (store, database) = open().await;
    let store = store.with_retention(Retention {
        quota_bytes: Some(QUOTA),
        ..Retention::default()
    });
    let world = Arc::new(World::new(store, 1).await);
    let (workspace, domain) = (world.workspace, world.domain);
    let mut other = PgConnection::connect(&database.url)
        .await
        .expect("connected");
    // Usage leaves room for a push, and history puts the total over.
    sqlx::query("UPDATE domains SET history_bytes = $1 WHERE workspace = $2 AND domain = $3")
        .bind(QUOTA as i64)
        .bind(&workspace.0[..])
        .bind(&domain.0[..])
        .execute(&mut other)
        .await
        .expect("history");
    sqlx::query(
        "UPDATE workspaces SET quota_pressure = TRUE, quota_crossings = 1 WHERE workspace = $1",
    )
    .bind(&workspace.0[..])
    .execute(&mut other)
    .await
    .expect("pressure");

    type Job = WriteJob<<PgBackend as Backend>::Write, ()>;
    let backend = world.store.backend();
    let group = WriteGroup { workspace, domain };
    let before = backend.writer_counts();
    let waits: Job = {
        let world = world.clone();
        Box::new(move |_| {
            Box::pin(async move {
                while world.store.backend().writer_counts().queued < before.queued + 3 {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                Ok(())
            })
        })
    };
    let reads: Job = {
        let url = database.url.clone();
        Box::new(move |txn| {
            Box::pin(async move {
                txn.lock(&LockPlan {
                    workspace: Some(workspace),
                    domains: vec![domain],
                    ..LockPlan::default()
                })
                .await?;
                txn.workspace(workspace).await?;
                let mut other = PgConnection::connect(&url).await.expect("connected");
                sqlx::query("UPDATE workspaces SET quota_pressure = FALSE WHERE workspace = $1")
                    .bind(&workspace.0[..])
                    .execute(&mut other)
                    .await
                    .expect("cleared");
                Ok(())
            })
        })
    };
    // The first job holds up the worker until the other two queue, so they
    // share the next transaction.
    let waiting = backend.write_grouped(group, waits);
    while backend.writer_counts().jobs == before.jobs {
        tokio::time::sleep(Duration::from_millis(1)).await;
    }
    let reading = backend.write_grouped(group, reads);
    let pushing = {
        let world = world.clone();
        tokio::spawn(async move {
            let op = world.op(0, |_| {});
            world.push(0, std::slice::from_ref(&op)).await.map(|_| ())
        })
    };
    let (waited, read, pushed) = tokio::join!(waiting, reading, pushing);
    waited.expect("waited");
    read.expect("read");
    pushed.expect("finished").expect("pushed");
    let after = backend.writer_counts();
    assert_eq!(after.transactions - before.transactions, 2);
    let (pressure, crossings): (bool, i64) = sqlx::query_as(
        "SELECT quota_pressure, quota_crossings FROM workspaces WHERE workspace = $1",
    )
    .bind(&workspace.0[..])
    .fetch_one(&mut other)
    .await
    .expect("the row");
    assert!(pressure, "the push found the total above the quota");
    assert_eq!(crossings, 2, "the push counted its crossing");
}

/// A real statement error fails one job through the batched `ROLLBACK TO`,
/// in the middle of a group and at its end: the jobs before it stay, its
/// head row update goes, and the next job takes the sequence it left.
#[tokio::test]
async fn a_statement_error_undoes_only_its_job() {
    type Job = WriteJob<<PgBackend as Backend>::Write, u64>;
    let (store, database) = open().await;
    let world = World::new(store, 1).await;
    let (workspace, domain) = (world.workspace, world.domain);
    let plan = LockPlan {
        workspace: Some(workspace),
        domains: vec![domain],
        ..LockPlan::default()
    };
    let job = |rid: Id| -> Job {
        let plan = plan.clone();
        Box::new(move |txn| {
            Box::pin(async move {
                txn.lock(&plan).await?;
                let row = txn.domain(workspace, domain).await?.expect("a row");
                let seq = row.head_seq + 1;
                let op = LiveOp {
                    rid,
                    device: Id::random().expect("random"),
                    counter: 1,
                    seq,
                    digest: Digest::ZERO,
                    delete: false,
                    covers: Vec::new(),
                    weight: 3,
                };
                txn.write_operation(
                    workspace,
                    domain,
                    &OperationWrite {
                        record: &[1, 2, 3],
                        op: &op,
                        class: OpClass::State,
                        new_rid: true,
                        progress: CheckpointProgress {
                            entries: row.entries_since_checkpoint + 1,
                            weight: row.weight_since_checkpoint + 3,
                            due: 0,
                            log_weight: row.log_weight + 3,
                            crossing_seen: 0,
                        },
                        usage: 3,
                        chain_head: ChainHeadRow {
                            counter: 1,
                            digest: Digest::ZERO,
                            seq,
                            policy_revision: 1,
                            generation: INITIAL_RESTORE_GENERATION,
                        },
                    },
                )
                .await?;
                Ok(seq)
            })
        })
    };
    let (taken, other, last) = (
        Id::random().expect("random"),
        Id::random().expect("random"),
        Id::random().expect("random"),
    );
    let backend = world.store.backend();
    let group = WriteGroup { workspace, domain };
    let start = world.pull(0, 0).await.head;
    let before = backend.writer_counts();
    // A second row for one rid breaks `rids_pkey`.
    let (first, middle, third, fourth, end) = tokio::join!(
        backend.write_grouped(group, job(taken)),
        backend.write_grouped(group, job(taken)),
        backend.write_grouped(group, job(other)),
        backend.write_grouped(group, job(last)),
        backend.write_grouped(group, job(taken)),
    );
    let after = backend.writer_counts();
    assert_eq!(after.transactions - before.transactions, 1, "one group");
    for failed in [middle, end] {
        let error = failed.expect_err("a duplicate rid").to_string();
        assert!(error.contains("rids_pkey"), "{error}");
    }
    assert_eq!(first.expect("kept"), start + 1);
    assert_eq!(third.expect("kept"), start + 2, "the sequence came back");
    assert_eq!(fourth.expect("kept"), start + 3);
    let mut connection = PgConnection::connect(&database.url)
        .await
        .expect("connected");
    let (head, entries, rids, heads): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT d.head_seq,
                (SELECT COUNT(*) FROM entries e
                 WHERE e.workspace = d.workspace AND e.domain = d.domain AND e.seq > $3),
                (SELECT COUNT(*) FROM rids r WHERE r.workspace = d.workspace AND r.rid = ANY($4)),
                (SELECT COUNT(*) FROM chain_heads h
                 WHERE h.workspace = d.workspace AND h.domain = d.domain AND h.seq > $3)
         FROM domains d WHERE d.workspace = $1 AND d.domain = $2",
    )
    .bind(&workspace.0[..])
    .bind(&domain.0[..])
    .bind(start as i64)
    .bind(vec![&taken.0[..], &other.0[..], &last.0[..]])
    .fetch_one(&mut connection)
    .await
    .expect("the counts");
    assert_eq!(head as u64, start + 3, "a failed job's update went");
    assert_eq!((entries, rids, heads), (3, 3, 3), "the kept jobs stayed");
}

/// The soak's shape: a queued push of a new `rid` takes three round trips
/// under its head row, plus a few for each transaction's locks. A push that
/// lists blobs, edits a live `rid` or runs under a quota takes more.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_queued_push_takes_three_round_trips() {
    const PUSHES: usize = 12;
    let (store, database) = open().await;
    let world = Arc::new(World::new(store, PUSHES).await);
    let mut holder = PgConnection::connect(&database.url)
        .await
        .expect("connected");
    let mut holding = holder.begin().await.expect("begun");
    sqlx::query("SELECT 1 FROM domains WHERE workspace = $1 AND domain = $2 FOR UPDATE")
        .bind(&world.workspace.0[..])
        .bind(&world.domain.0[..])
        .fetch_one(&mut *holding)
        .await
        .expect("the head row");
    let before = world.store.backend().writer_counts();
    let mut pushes = Vec::new();
    for device in 0..PUSHES {
        let world = world.clone();
        pushes.push(tokio::spawn(async move {
            let op = world.op(device, |_| {});
            world
                .push(device, std::slice::from_ref(&op))
                .await
                .expect("pushed");
        }));
    }
    let deadline = Instant::now() + Duration::from_secs(30);
    while world.store.backend().writer_counts().queued - before.queued < PUSHES as u64 {
        assert!(Instant::now() < deadline, "the pushes never queued");
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    holding.rollback().await.expect("let go");
    for push in pushes {
        push.await.expect("finished");
    }
    let after = world.store.backend().writer_counts();
    let (jobs, transactions) = (
        after.jobs - before.jobs,
        after.transactions - before.transactions,
    );
    let round_trips = after.round_trips - before.round_trips;
    assert_eq!(jobs, PUSHES as u64);
    assert!(transactions <= 2, "{transactions} transactions");
    assert!(
        round_trips <= 3 * jobs + 3 * transactions,
        "{round_trips} round trips for {jobs} pushes in {transactions} transactions"
    );
}

/// A push's head row changes go in one update, so a busy domain's row grows
/// one version per operation.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn an_operation_updates_its_head_row_once() {
    const PUSHES: i64 = 20;
    let (store, database) = open().await;
    let world = World::new(store, 1).await;
    let mut previous = Digest::ZERO;
    for counter in 1..=PUSHES as u64 {
        let op = world.op(0, |op| {
            op.counter = counter;
            op.previous = previous;
        });
        world
            .push(0, std::slice::from_ref(&op))
            .await
            .expect("pushed");
        previous = op.digest();
    }
    // A backend hands in its counters as it exits.
    world.store.backend().close().await;
    let mut connection = PgConnection::connect(&database.url)
        .await
        .expect("connected");
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let (inserted, updated): (i64, i64) = sqlx::query_as(
            "SELECT o.n_tup_ins, d.n_tup_upd
             FROM pg_stat_user_tables o, pg_stat_user_tables d
             WHERE o.relname = 'operations' AND d.relname = 'domains'",
        )
        .fetch_one(&mut connection)
        .await
        .expect("the counters");
        if inserted == PUSHES {
            // The workspace's creation updated it a few times too.
            assert!(
                updated < 2 * PUSHES,
                "{updated} updates of the head row in {PUSHES} pushes"
            );
            return;
        }
        assert!(
            Instant::now() < deadline,
            "{inserted} inserts counted of {PUSHES}"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Runs `push` and `other` at once and returns how long both took.
async fn together(
    push: impl std::future::Future<Output = ()>,
    other: impl std::future::Future<Output = ()>,
) -> Duration {
    let started = Instant::now();
    tokio::join!(push, other);
    started.elapsed()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pushes_commit_in_parallel_unless_one_changes_the_policy() {
    let database = migrated(&Cluster::shared(tmp())).await;
    let store = Arc::new(instance(&database.url).await);
    let mut first = World::on(store.clone(), 1).await;
    let restricted = add_domain(&mut first).await;
    let second = World::on(store.clone(), 1).await;
    // Every write now holds its locks for 600 ms after its policy read.
    let delay = Duration::from_millis(600);
    store.backend().inject_policy_read_delay(Some(delay));
    let serial = (delay * 2).saturating_sub(Duration::from_millis(100));

    let a = first.op(0, |_| {});
    let b = second.op(0, |_| {});
    let elapsed = together(
        async {
            drop(
                first
                    .push(0, std::slice::from_ref(&a))
                    .await
                    .expect("pushed"),
            )
        },
        async { drop(second.push(0, &[b]).await.expect("pushed")) },
    )
    .await;
    assert!(
        elapsed < serial,
        "pushes into two workspaces took {elapsed:?}"
    );

    let c = first.op(0, |op| {
        op.counter = 2;
        op.previous = a.digest();
    });
    let d = first.op(0, |op| op.domain = restricted);
    let elapsed = together(
        async {
            drop(
                first
                    .push(0, std::slice::from_ref(&c))
                    .await
                    .expect("pushed"),
            )
        },
        async { drop(first.push(0, &[d]).await.expect("pushed")) },
    )
    .await;
    assert!(
        elapsed < serial,
        "pushes into two domains of one workspace took {elapsed:?}"
    );

    // A policy change waits for the push that holds the shared lock.
    let e = first.op(0, |op| {
        op.counter = 3;
        op.previous = c.digest();
    });
    let workspace = first.workspace;
    let pushes = [e];
    let (pushed, waited) = tokio::join!(first.push(0, &pushes), async {
        tokio::time::sleep(Duration::from_millis(150)).await;
        let started = Instant::now();
        store
            .backend()
            .write(Box::new(move |txn: &mut sync_store_postgres::PgTxn| {
                Box::pin(async move {
                    txn.lock(&LockPlan {
                        workspace: Some(workspace),
                        policy_exclusive: true,
                        ..LockPlan::default()
                    })
                    .await
                })
            }))
            .await
            .expect("the policy lock");
        started.elapsed()
    });
    pushed.expect("pushed");
    assert!(
        waited >= Duration::from_millis(300),
        "the policy change waited {waited:?} for the push in flight"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_policy_lock_writes_no_row() {
    let (store, database) = open().await;
    let world = World::new(store, 1).await;
    let mut connection = PgConnection::connect(&database.url)
        .await
        .expect("connects");
    let workspace = world.workspace.0.to_vec();
    let before = versions(&mut connection, &workspace).await;
    let mut previous = Digest::ZERO;
    for counter in 1..=5 {
        let op = world.op(0, |op| {
            op.counter = counter;
            op.previous = previous;
        });
        previous = op.digest();
        world.push(0, &[op]).await.expect("pushed");
    }
    assert_eq!(
        versions(&mut connection, &workspace).await,
        before,
        "pushes leave the workspace and key-sequence rows unwritten"
    );
    connection.close().await.expect("closed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn no_push_holds_the_notification_lock() {
    // Sessions that ask for synchronous commit wait for a standby that
    // never comes, holding the notification lock if their transaction sent
    // a notification; the store's sessions commit locally. The blocker
    // writes a row, so its commit has a record to wait on.
    let cluster = Arc::new(Cluster::start(
        tmp(),
        &[
            ("synchronous_standby_names", "'nobody'"),
            ("synchronous_commit", "local"),
        ],
    ));
    let database = migrated(&cluster).await;
    let world = World::new(instance(&database.url).await, 1).await;

    let mut blocker = PgConnection::connect(&database.url)
        .await
        .expect("connects");
    let (pid,): (i32,) = sqlx::query_as("SELECT pg_backend_pid()")
        .fetch_one(&mut blocker)
        .await
        .expect("pid");
    let blocked = tokio::spawn(async move {
        sqlx::raw_sql(
            "CREATE TABLE blocker (x INT); SET synchronous_commit = on;
             BEGIN; INSERT INTO blocker VALUES (1); NOTIFY noura_blocker; COMMIT;",
        )
        .execute(&mut blocker)
        .await
        .map(|_| ())
    });
    let mut observer = PgConnection::connect(&database.url)
        .await
        .expect("connects");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        // The notification lock: an object lock on database 0 of class
        // pg_database.
        let (holding,): (bool,) = sqlx::query_as(
            "SELECT EXISTS (
               SELECT 1 FROM pg_locks
               WHERE pid = $1 AND locktype = 'object' AND database = 0
                 AND classid = 'pg_database'::regclass AND objid = 0
                 AND mode = 'AccessExclusiveLock' AND granted
             )",
        )
        .bind(pid)
        .fetch_one(&mut observer)
        .await
        .expect("locks");
        if holding {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the blocker never held the notification lock"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    // A transaction that notifies can't commit now.
    let mut control = PgConnection::connect(&database.url)
        .await
        .expect("connects");
    let refused = sqlx::raw_sql("SET lock_timeout = '300ms'; BEGIN; NOTIFY noura_control; COMMIT;")
        .execute(&mut control)
        .await;
    assert!(
        refused.is_err(),
        "a notification inside a transaction waits for the notification lock"
    );

    // Pushes commit and answer all the same, more of them than the
    // instance has connections, while its announcer waits for the lock.
    let mut previous = Digest::ZERO;
    let pushes = CONNECTIONS as u64 + 8;
    for counter in 1..=pushes {
        let op = world.op(0, |op| {
            op.counter = counter;
            op.previous = previous;
        });
        previous = op.digest();
        tokio::time::timeout(Duration::from_secs(5), world.push(0, &[op]))
            .await
            .expect("the push waits neither for the notification lock nor for a connection")
            .expect("pushed");
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        let (waiting,): (bool,) = sqlx::query_as(
            "SELECT EXISTS (
               SELECT 1 FROM pg_locks l JOIN pg_stat_activity a ON a.pid = l.pid
               WHERE a.application_name = 'noura-sync-server'
                 AND l.locktype = 'object' AND l.database = 0
                 AND l.classid = 'pg_database'::regclass AND l.objid = 0
                 AND NOT l.granted
             )",
        )
        .fetch_one(&mut observer)
        .await
        .expect("locks");
        if waiting {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the announcer never waited for the notification lock"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let page = tokio::time::timeout(Duration::from_secs(5), world.pull(0, 0))
        .await
        .expect("a pull gets a connection");
    assert_eq!(page.head, 2 + pushes);
    tokio::time::timeout(Duration::from_secs(5), world.store.backend().close())
        .await
        .expect("the backend closes while the lock is held");

    sqlx::query("SELECT pg_cancel_backend($1)")
        .bind(pid)
        .execute(&mut observer)
        .await
        .expect("the blocker is cancelled");
    let _ = blocked.await;
    observer.close().await.expect("closed");
}

/// How many advisory lock requests wait in the connection's database.
async fn waiting_advisory_locks(connection: &mut PgConnection) -> i64 {
    let (waiting,): (i64,) = sqlx::query_as(
        "SELECT count(*) FROM pg_locks
         WHERE locktype = 'advisory' AND NOT granted
           AND database = (SELECT oid FROM pg_database WHERE datname = current_database())",
    )
    .fetch_one(connection)
    .await
    .expect("locks");
    waiting
}

async fn until_waiting(connection: &mut PgConnection, count: i64) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while waiting_advisory_locks(connection).await < count {
        assert!(
            Instant::now() < deadline,
            "{count} requests never waited for the policy lock"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_push_reads_the_state_a_policy_change_it_waited_for_left() {
    // With a default of REPEATABLE READ, a push that names no isolation
    // takes its snapshot before it waits for the policy lock, and then
    // meets the head row the change rewrote. The store names READ
    // COMMITTED, so the push reads after the lock.
    let database = Cluster::shared(tmp()).database().await;
    let mut observer = PgConnection::connect(&database.url)
        .await
        .expect("connects");
    sqlx::raw_sql(
        "DO $$ BEGIN EXECUTE format(
           'ALTER DATABASE %I SET default_transaction_isolation = %L',
           current_database(), 'repeatable read'); END $$",
    )
    .execute(&mut observer)
    .await
    .expect("the default changes");
    sync_store_postgres::migrate(&database.url)
        .await
        .expect("migrated");
    sync_store_postgres::store_secret_check(&database.url, [1; 32], INITIAL_RESTORE_GENERATION)
        .await
        .expect("secret check");
    let world = Arc::new(World::new(instance(&database.url).await, 1).await);

    // Another session holds the workspace's policy lock, so a change
    // queues for it, then a push behind the change.
    let mut holder = PgConnection::connect(&database.url)
        .await
        .expect("connects");
    let mut key = [0; 8];
    key.copy_from_slice(&world.workspace.0[..8]);
    sqlx::raw_sql("BEGIN")
        .execute(&mut holder)
        .await
        .expect("begun");
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(i64::from_be_bytes(key))
        .execute(&mut holder)
        .await
        .expect("the policy lock");
    let (domain, change, epoch) = create_domain(&world);
    let changing = {
        let store = world.store.clone();
        let existing = vec![world.domain];
        tokio::spawn(async move {
            sync_store::conformance::inject_change(&store, change, existing, Some((domain, epoch)))
                .await
        })
    };
    until_waiting(&mut observer, 1).await;
    let pushing = {
        let world = world.clone();
        tokio::spawn(async move { world.push(0, &[world.op(0, |_| {})]).await })
    };
    until_waiting(&mut observer, 2).await;
    sqlx::raw_sql("COMMIT")
        .execute(&mut holder)
        .await
        .expect("committed");

    changing
        .await
        .expect("the change ends")
        .expect("the change commits");
    let pushed = pushing
        .await
        .expect("the push ends")
        .expect("the push commits after the change");
    // The genesis and epoch entries, the change's policy entry, then the
    // push's record.
    assert_eq!(pushed.receipts[0].seq, 4);
    assert_eq!(pushed.policy_revision, 2);
    holder.close().await.expect("closed");
    observer.close().await.expect("closed");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_pull_on_one_instance_wakes_when_another_commits_and_only_then() {
    let database = migrated(&Cluster::shared(tmp())).await;
    let first = Arc::new(instance(&database.url).await);
    let second = Arc::new(instance(&database.url).await);
    let world = Arc::new(World::on(first, 2).await);
    let wait_on_second = |after: u64, seconds: u32| {
        let world = world.clone();
        let second = second.clone();
        tokio::spawn(async move {
            let started = Instant::now();
            let response = second
                .pull(
                    world.devices[1].session,
                    world.workspace,
                    PullRequest {
                        cursors: List(vec![PullCursor {
                            domain: world.domain,
                            after,
                        }]),
                        wait_seconds: seconds,
                    },
                )
                .await
                .expect("pull");
            (started.elapsed(), response)
        })
    };

    // A push that rolls back wakes nobody.
    let waiting = wait_on_second(2, 3);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let good = world.op(0, |_| {});
    let bad = world.op(0, |op| {
        op.counter = 2;
        op.previous = Digest([7; 32]);
    });
    world
        .push(0, &[good.clone(), bad])
        .await
        .expect_err("the push rolls back");
    let (elapsed, response) = waiting.await.expect("the pull returns");
    assert!(response.pages[0].entries.is_empty());
    assert!(
        elapsed >= Duration::from_millis(2_900),
        "a rolled-back push woke the pull after {elapsed:?}"
    );

    // A push that commits on the first instance wakes the second's pull.
    let waiting = wait_on_second(2, 20);
    tokio::time::sleep(Duration::from_millis(300)).await;
    world
        .push(0, std::slice::from_ref(&good))
        .await
        .expect("pushed");
    let (elapsed, response) = waiting.await.expect("the pull returns");
    assert!(elapsed < Duration::from_secs(10), "woke after {elapsed:?}");
    let entries = &response.pages[0].entries;
    assert_eq!(entries.len(), 1);
    assert!(matches!(&entries[0].record, EntryRecord::Operation(op) if *op == good));
}

/// Raising the restore generation gives each completed blob no operation
/// lists its fresh time in the same transaction, and leaves listed, marked
/// and incomplete blobs alone (§19).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn raising_the_generation_refreshes_unlisted_blobs() {
    let cluster = Cluster::shared(tmp());
    let database = migrated(&cluster).await;
    let mut connection = PgConnection::connect(&database.url)
        .await
        .expect("connected");
    let workspace = &[7u8; 16][..];
    for (blob, complete, marked) in [
        (1u8, true, false),
        (2, true, false),
        (3, true, true),
        (4, false, false),
    ] {
        sqlx::query(
            "INSERT INTO blobs (workspace, blob, domain, device, length, digest, upload_offset,
                                complete, delete_after, marked, live_listings)
             VALUES ($1, $2, $1, $1, 4096, $1, 0, $3, 5, $4, 0)",
        )
        .bind(workspace)
        .bind(&[blob; 16][..])
        .bind(complete)
        .bind(marked)
        .execute(&mut connection)
        .await
        .expect("a blob");
    }
    sqlx::query("INSERT INTO blob_listings (workspace, blob, domain, seq) VALUES ($1, $2, $1, 1)")
        .bind(workspace)
        .bind(&[2u8; 16][..])
        .execute(&mut connection)
        .await
        .expect("a listing");

    sync_store_postgres::raise_generation(&database.url, 1, 900)
        .await
        .expect("raised");

    let rows: Vec<(Vec<u8>, Option<i64>)> =
        sqlx::query_as("SELECT blob, delete_after FROM blobs ORDER BY blob")
            .fetch_all(&mut connection)
            .await
            .expect("read");
    let times: Vec<_> = rows.into_iter().map(|(_, at)| at).collect();
    assert_eq!(times, vec![Some(900), Some(5), Some(5), Some(5)]);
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
/// through an index on each table, rather than reading every row. The
/// tables are empty here, so the planner would scan them anyway unless
/// told not to.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_expiry_sweep_finds_expired_rows_through_an_index() {
    let database = migrated(&Cluster::shared(tmp())).await;
    let mut connection = PgConnection::connect(&database.url)
        .await
        .expect("connected");
    sqlx::query("SET enable_seqscan = off")
        .execute(&mut connection)
        .await
        .expect("set");
    for table in SWEPT {
        // The table names are this file's constants.
        let plan: Vec<(String,)> = sqlx::query_as(sqlx::AssertSqlSafe(format!(
            "EXPLAIN DELETE FROM {table} WHERE expires_at <= 0"
        )))
        .fetch_all(&mut connection)
        .await
        .expect("a plan");
        let steps: Vec<&str> = plan.iter().map(|step| step.0.trim()).collect();
        assert!(
            steps
                .iter()
                .any(|step| step.contains("Index Scan")
                    && step.contains(&format!(" {table}_by_expiry"))),
            "{table}: {steps:?}"
        );
        assert!(
            !steps.iter().any(|step| step.contains("Seq Scan")),
            "{table}: {steps:?}"
        );
    }
}

/// Sets each of `workspaces`' ordinals to its place in the list, from 1.
async fn number(connection: &mut PgConnection, workspaces: &[Id]) {
    for (index, workspace) in workspaces.iter().enumerate() {
        sqlx::query("UPDATE workspaces SET ordinal = $1 WHERE workspace = $2")
            .bind(index as i64 + 1)
            .bind(&workspace.0[..])
            .execute(&mut *connection)
            .await
            .expect("numbered");
    }
}

const ORDER_MIGRATION: &str = include_str!("../../migrations/0014_workspace_order.sql");

/// Workspaces numbered in another order take the order of the
/// transactions that wrote their genesis. Where a restore wrote them all in
/// one, each owner's take the order of the chain heads their genesis
/// records, and workspaces at one head keep the order they had.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn the_order_migration_numbers_workspaces_in_creation_order() {
    let (store, database) = open().await;
    let (world, created) = workspaces_created_in_turn(store, 4).await;
    let other = World::on(world.store.clone(), 1).await;
    let card = other.devices[0].keys.card(other.account);
    let (body, genesis, _) = creation(&other.devices[0].keys, &other.links, &[card]);
    other
        .store
        .create_workspace(other.devices[0].session, body)
        .await
        .expect("created");
    let tied = vec![other.workspace, genesis.body.workspace];
    let swapped: Vec<Id> = tied.iter().rev().copied().collect();
    let reversed: Vec<Id> = created.iter().rev().copied().collect();

    let mut connection = PgConnection::connect(&database.url)
        .await
        .expect("connected");
    number(
        &mut connection,
        &[reversed.clone(), swapped.clone()].concat(),
    )
    .await;
    assert_ne!(workspace_order(&world.store, world.account).await, created);
    sqlx::raw_sql(ORDER_MIGRATION)
        .execute(&mut connection)
        .await
        .expect("migrated");
    assert_eq!(workspace_order(&world.store, world.account).await, created);
    assert_eq!(workspace_order(&other.store, other.account).await, tied);

    // A restore writes every genesis in one transaction.
    sqlx::raw_sql("UPDATE policy_changes SET record = record WHERE revision = 1")
        .execute(&mut connection)
        .await
        .expect("rewritten");
    number(&mut connection, &[reversed, swapped.clone()].concat()).await;
    sqlx::raw_sql(ORDER_MIGRATION)
        .execute(&mut connection)
        .await
        .expect("migrated");
    assert_eq!(workspace_order(&world.store, world.account).await, created);
    assert_eq!(workspace_order(&other.store, other.account).await, swapped);
}

/// Migration 0014 on 50,000 workspaces of 5,000 owners, timed. 0010's
/// backfill took 47 seconds on as many in SQLite.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "a measurement; run it with --ignored"]
async fn the_order_migration_on_fifty_thousand_workspaces() {
    let (_store, database) = open().await;
    let mut connection = PgConnection::connect(&database.url)
        .await
        .expect("connected");
    sqlx::raw_sql(
        "INSERT INTO workspaces (workspace, owner, creation_digest, creation_response,
                                 policy_revision, policy_head)
         SELECT decode(lpad(to_hex(i), 32, '0'), 'hex'), decode(lpad(to_hex(i % 5000), 32, '0'), 'hex'),
                '\\x00', '\\x', 1, '\\x00'
         FROM generate_series(1, 50000) AS i;
         INSERT INTO policy_changes (workspace, revision, digest, record)
         SELECT workspace, 1, '\\x00',
                decode(repeat('00', 96), 'hex') || owner || decode(repeat('00', 32), 'hex')
                    || decode(lpad(to_hex((random() * 100)::int), 16, '0'), 'hex')
                    || decode(repeat('00', 120), 'hex')
         FROM workspaces;",
    )
    .execute(&mut connection)
    .await
    .expect("filled");
    let started = Instant::now();
    sqlx::raw_sql(ORDER_MIGRATION)
        .execute(&mut connection)
        .await
        .expect("migrated");
    eprintln!("0014 on 50,000 workspaces took {:?}", started.elapsed());
}
