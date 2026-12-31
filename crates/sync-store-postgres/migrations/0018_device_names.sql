-- Encrypted device names (docs/workspace-format/sync-v2.md §7).
-- Each device publishes one signed Padmé-padded ciphertext record per account
-- and wraps its fresh 32-byte key in one signed X-Wing HPKE envelope per
-- active card (and for itself while pending approval). Rows are deleted in
-- the same transaction when cards are removed, sessions ended, accounts reset
-- or deleted, or pending approval requests expire.
CREATE TABLE device_names (
    account BYTEA NOT NULL,
    device BYTEA NOT NULL,
    revision BIGINT NOT NULL,
    record BYTEA NOT NULL,
    PRIMARY KEY (account, device)
);

CREATE TABLE device_name_envelopes (
    account BYTEA NOT NULL,
    device BYTEA NOT NULL,
    recipient BYTEA NOT NULL,
    revision BIGINT NOT NULL,
    by_owner SMALLINT NOT NULL DEFAULT 0,
    envelope BYTEA NOT NULL,
    PRIMARY KEY (account, device, recipient)
);

CREATE INDEX device_name_envelopes_by_recipient
    ON device_name_envelopes (account, recipient);
