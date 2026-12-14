-- Run leases (docs/workspace-format/sync-v2.md §34): one row per run of an
-- account, keyed by workspace, account and lease ID. The lease ID derives
-- from the run's ID so the server never sees it, and the account keeps one
-- account's leases apart from another's in a shared workspace. A row holds
-- the current record's epoch, holder and state (1 held, 2 released,
-- 3 closed), the signed record, the second the server accepted it by its
-- own clock, its ttl, and the latest move request at that epoch. The
-- maintenance pass deletes a closed lease 24 hours after its last write.
-- The table starts empty, so the migration takes no time on a full store.
CREATE TABLE run_leases (
    workspace BYTEA NOT NULL,
    lease BYTEA NOT NULL,
    account BYTEA NOT NULL,
    epoch BIGINT NOT NULL,
    holder BYTEA,
    state SMALLINT NOT NULL,
    record BYTEA NOT NULL,
    written_at BIGINT NOT NULL,
    ttl INTEGER NOT NULL,
    request BYTEA,
    PRIMARY KEY (workspace, account, lease)
);

CREATE INDEX run_leases_by_account ON run_leases (account, workspace, state);
CREATE INDEX run_leases_closed ON run_leases (state, written_at);
