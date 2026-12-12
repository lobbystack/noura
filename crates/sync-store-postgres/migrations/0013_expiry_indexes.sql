-- An index for the expiry sweep, which deletes the invitations past their
-- expiry every 10 seconds (§26) and scanned the table whole without it.
-- The other tables it sweeps have theirs.
CREATE INDEX invitations_by_expiry ON invitations (expires_at);
