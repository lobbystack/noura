-- Workspace order (docs/workspace-format/sync-v2.md §20): with billing on,
-- the oldest of an owner's workspaces stay active. 0010 numbered the
-- workspaces that existed then by ID. No table dates a workspace and
-- SQLite keeps no order of insertion, so this numbers each owner's
-- workspaces by the seqno of the owner's chain head that its genesis
-- records, 8 big-endian bytes at a fixed place in the record: a workspace
-- created later records the same head or a later one. Workspaces at one
-- head keep the order they had. The server already numbers a new
-- workspace after every other when it creates it.
UPDATE workspaces SET ordinal = ordered.position
FROM (
    SELECT w.workspace AS workspace,
           ROW_NUMBER() OVER (ORDER BY head.seqno IS NULL, head.seqno, w.ordinal, w.workspace)
               AS position
    FROM workspaces AS w
    LEFT JOIN (
        SELECT p.workspace AS workspace, substr(p.record, 145, 8) AS seqno, substr(p.record, 97, 16) AS account
        FROM policy_changes AS p
        WHERE p.revision = 1
    ) AS head ON head.workspace = w.workspace AND head.account = w.owner
) AS ordered
WHERE ordered.workspace = workspaces.workspace;
