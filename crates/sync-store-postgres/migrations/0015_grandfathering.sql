-- Plans that accounts keep from before the server sold plans
-- (docs/workspace-format/sync-v2.md §20, Grandfathering).
-- `sync-server billing grandfather` gives one to every account that exists
-- when it runs, and records the decision, which `serve` asks for before it
-- sells plans on a server that holds accounts.
CREATE TABLE grandfathered_plans (
    account BYTEA PRIMARY KEY,
    plan TEXT NOT NULL
);

CREATE TABLE grandfathering (
    id SMALLINT PRIMARY KEY CHECK (id = 1),
    plan TEXT NOT NULL,
    accounts BIGINT NOT NULL
);
