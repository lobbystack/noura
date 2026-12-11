-- Indexes for reads that scanned a whole table: an account's enrolled
-- cards for the devices list (§7), the workspaces under quota pressure
-- that each maintenance pass samples (§19), and the ended invitations
-- that the expiry sweep deletes (§26).
CREATE INDEX cards_by_account ON cards (account, device);
CREATE INDEX workspaces_pressured ON workspaces (workspace) WHERE quota_pressure = 1;
CREATE INDEX ended_invitations_by_expiry ON ended_invitations (expires_at);
