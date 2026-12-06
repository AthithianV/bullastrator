-- Collapse legacy OWNER role into ADMIN at the workspace level and enforce
-- the simplified workspace role set (VIEWER, EDITOR, ADMIN).
CREATE TABLE IF NOT EXISTS "workspace_members_new" (
    "workspace_id" TEXT NOT NULL,
    "user_id" TEXT NOT NULL,
    "role" TEXT NOT NULL
        CHECK ("role" IN ('VIEWER', 'EDITOR', 'ADMIN')),
    "created_at" TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,

    PRIMARY KEY ("workspace_id", "user_id"),

    FOREIGN KEY ("workspace_id")
        REFERENCES "workspaces" ("id")
        ON DELETE CASCADE,

    FOREIGN KEY ("user_id")
        REFERENCES "users" ("id")
        ON DELETE CASCADE
);

INSERT INTO "workspace_members_new" ("workspace_id", "user_id", "role", "created_at")
SELECT
    "workspace_id",
    "user_id",
    CASE
        WHEN upper(trim("role")) IN ('ADMIN', 'OWNER') THEN 'ADMIN'
        WHEN upper(trim("role")) = 'EDITOR' THEN 'EDITOR'
        ELSE 'VIEWER'
    END,
    "created_at"
FROM "workspace_members";

DROP TABLE "workspace_members";
ALTER TABLE "workspace_members_new" RENAME TO "workspace_members";

CREATE INDEX IF NOT EXISTS "idx_workspace_members_user_id"
    ON "workspace_members" ("user_id");

CREATE INDEX IF NOT EXISTS "idx_workspace_members_workspace_id"
    ON "workspace_members" ("workspace_id");

-- Connection roles only support VIEWER and EDITOR (no connection ADMIN),
-- and folders/queues inherit directly from the connection role.
CREATE TABLE IF NOT EXISTS "user_connection_roles_new" (
    "user_id" TEXT NOT NULL,
    "connection_id" TEXT NOT NULL,
    "role" TEXT NOT NULL
        CHECK ("role" IN ('VIEWER', 'EDITOR')),

    PRIMARY KEY ("user_id", "connection_id"),

    FOREIGN KEY ("user_id")
        REFERENCES "users" ("id")
        ON DELETE CASCADE,

    FOREIGN KEY ("connection_id")
        REFERENCES "connections" ("id")
        ON DELETE CASCADE
);

INSERT INTO "user_connection_roles_new" ("user_id", "connection_id", "role")
SELECT
    "user_id",
    "connection_id",
    CASE
        WHEN upper(trim("role")) IN ('EDITOR', 'ADMIN', 'OWNER') THEN 'EDITOR'
        ELSE 'VIEWER'
    END
FROM "user_connection_roles";

DROP TABLE "user_connection_roles";
ALTER TABLE "user_connection_roles_new" RENAME TO "user_connection_roles";

CREATE INDEX IF NOT EXISTS "idx_user_connection_roles_connection_id"
    ON "user_connection_roles" ("connection_id");

DROP TABLE IF EXISTS "user_folder_roles";
DROP TABLE IF EXISTS "user_queue_roles";
