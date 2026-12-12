-- Indexes for the expiry sweep, which deletes the rows past their expiry
-- from each of these tables every 10 seconds (§26) and scanned each table
-- whole without them. reset_codes and ended_invitations have theirs.
CREATE INDEX magic_links_by_expiry ON magic_links (expires_at);
CREATE INDEX pending_passkeys_by_expiry ON pending_passkeys (expires_at);
CREATE INDEX ceremonies_by_expiry ON ceremonies (expires_at);
CREATE INDEX challenges_by_expiry ON challenges (expires_at);
CREATE INDEX approval_requests_by_expiry ON approval_requests (expires_at);
CREATE INDEX approval_offers_by_expiry ON approval_offers (expires_at);
CREATE INDEX device_grants_by_expiry ON device_grants (expires_at);
CREATE INDEX invitations_by_expiry ON invitations (expires_at);
