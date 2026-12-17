-- Run blobs and browser state (docs/workspace-format/sync-v2.md §35).
-- A run blob belongs to one lease and account, holds the signed blob
-- envelopes that carry its fresh key, and counts toward the workspace's
-- quota while its row is unmarked. A closed lease sets delete_after on its
-- blobs 24 hours after it closes. One browser-state row holds each Orb's
-- one blob per account, keyed by the Orb key and bounded by the body limit.
CREATE TABLE run_blobs (
    workspace BLOB NOT NULL,
    blob BLOB NOT NULL,
    lease BLOB NOT NULL,
    account BLOB NOT NULL,
    device BLOB NOT NULL,
    length INTEGER NOT NULL,
    digest BLOB NOT NULL,
    upload_offset INTEGER NOT NULL,
    complete INTEGER NOT NULL,
    delete_after INTEGER,
    marked INTEGER NOT NULL DEFAULT 0,
    envelopes BLOB NOT NULL,
    PRIMARY KEY (workspace, blob)
) STRICT, WITHOUT ROWID;

CREATE INDEX run_blobs_collectable ON run_blobs (delete_after) WHERE delete_after IS NOT NULL;
CREATE INDEX run_blobs_by_lease ON run_blobs (workspace, account, lease);

CREATE TABLE run_blob_segments (
    workspace BLOB NOT NULL,
    blob BLOB NOT NULL,
    idx INTEGER NOT NULL,
    hash BLOB NOT NULL,
    PRIMARY KEY (workspace, blob, idx)
) STRICT, WITHOUT ROWID;

CREATE TABLE browser_states (
    workspace BLOB NOT NULL,
    account BLOB NOT NULL,
    orb_key BLOB NOT NULL,
    device BLOB NOT NULL,
    length INTEGER NOT NULL,
    digest BLOB NOT NULL,
    envelopes BLOB NOT NULL,
    data BLOB NOT NULL,
    PRIMARY KEY (workspace, account, orb_key)
) STRICT, WITHOUT ROWID;

CREATE INDEX browser_states_by_key ON browser_states (workspace, orb_key);
