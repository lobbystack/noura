-- Run blobs and browser state (docs/workspace-format/sync-v2.md §35).
-- A run blob belongs to one lease and account, holds the signed blob
-- envelopes that carry its fresh key, and counts toward the workspace's
-- quota while its row is unmarked. A closed lease sets delete_after on its
-- blobs 24 hours after it closes. One browser-state row holds each Orb's
-- one blob per account, keyed by the Orb key and bounded by the body limit.
CREATE TABLE run_blobs (
    workspace BYTEA NOT NULL,
    blob BYTEA NOT NULL,
    lease BYTEA NOT NULL,
    account BYTEA NOT NULL,
    device BYTEA NOT NULL,
    length BIGINT NOT NULL,
    digest BYTEA NOT NULL,
    upload_offset BIGINT NOT NULL,
    complete BOOLEAN NOT NULL,
    delete_after BIGINT,
    marked BOOLEAN NOT NULL DEFAULT FALSE,
    envelopes BYTEA NOT NULL,
    PRIMARY KEY (workspace, blob)
);

CREATE INDEX run_blobs_collectable ON run_blobs (delete_after) WHERE delete_after IS NOT NULL;
CREATE INDEX run_blobs_by_lease ON run_blobs (workspace, account, lease);

CREATE TABLE run_blob_segments (
    workspace BYTEA NOT NULL,
    blob BYTEA NOT NULL,
    idx BIGINT NOT NULL,
    hash BYTEA NOT NULL,
    PRIMARY KEY (workspace, blob, idx)
);

CREATE TABLE browser_states (
    workspace BYTEA NOT NULL,
    account BYTEA NOT NULL,
    orb_key BYTEA NOT NULL,
    device BYTEA NOT NULL,
    length BIGINT NOT NULL,
    digest BYTEA NOT NULL,
    envelopes BYTEA NOT NULL,
    data BYTEA NOT NULL,
    PRIMARY KEY (workspace, account, orb_key)
);

CREATE INDEX browser_states_by_key ON browser_states (workspace, orb_key);
