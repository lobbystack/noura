-- Workspace order (docs/workspace-format/sync-v2.md §20): with billing on,
-- the oldest of an owner's workspaces stay active. 0010 numbered the
-- workspaces that existed then in the order it read them. No table dates
-- a workspace, so this numbers them by the transaction that wrote each
-- one's genesis policy change, which no later write replaces: an older
-- transaction is an older workspace. Rows a restore wrote in one
-- transaction fall back to the seqno of the owner's chain head that the
-- genesis records, 8 big-endian bytes at a fixed place in the record, then
-- to the order they had. The server already numbers a new workspace after
-- every other when it creates it.
UPDATE workspaces AS w SET ordinal = ordered.position
FROM (
    SELECT w.workspace,
           ROW_NUMBER() OVER (
               ORDER BY age(p.xmin) DESC NULLS LAST,
                        CASE WHEN substring(p.record FROM 97 FOR 16) = w.owner
                             THEN substring(p.record FROM 145 FOR 8) END NULLS LAST,
                        w.ordinal, w.workspace
           ) AS position
    FROM workspaces AS w
    LEFT JOIN policy_changes AS p ON p.workspace = w.workspace AND p.revision = 1
) AS ordered
WHERE ordered.workspace = w.workspace;
