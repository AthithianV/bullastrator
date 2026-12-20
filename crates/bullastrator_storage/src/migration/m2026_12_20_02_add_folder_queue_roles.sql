-- Add folder_scope and queue_scope to user_connection_roles.
-- Existing connection grants migrate as 'ALL' so current members are not locked out,
-- while new grants default to 'SELECTED' (least privilege).
CREATE TABLE IF NOT EXISTS "user_connection_roles_new" (
    "user_id" TEXT NOT NULL,
    "connection_id" TEXT NOT NULL,
    "role" TEXT NOT NULL
        CHECK ("role" IN ('VIEWER', 'EDITOR')),
    "folder_scope" TEXT NOT NULL DEFAULT 'SELECTED'
        CHECK ("folder_scope" IN ('SELECTED', 'ALL')),
    "queue_scope" TEXT NOT NULL DEFAULT 'SELECTED'
        CHECK ("queue_scope" IN ('SELECTED', 'ALL')),

    PRIMARY KEY ("user_id", "connection_id"),

    FOREIGN KEY ("user_id")
        REFERENCES "users" ("id")
        ON DELETE CASCADE,

    FOREIGN KEY ("connection_id")
        REFERENCES "connections" ("id")
        ON DELETE CASCADE
);

INSERT INTO "user_connection_roles_new" ("user_id", "connection_id", "role", "folder_scope", "queue_scope")
SELECT
    "user_id",
    "connection_id",
    "role",
    'ALL',
    'ALL'
FROM "user_connection_roles";

DROP TABLE "user_connection_roles";
ALTER TABLE "user_connection_roles_new" RENAME TO "user_connection_roles";

CREATE INDEX IF NOT EXISTS "idx_user_connection_roles_connection_id"
    ON "user_connection_roles" ("connection_id");

-- Explicit folder-level access grants.
CREATE TABLE IF NOT EXISTS "user_folder_roles" (
    "user_id" TEXT NOT NULL,
    "folder_id" TEXT NOT NULL,
    "role" TEXT NOT NULL
        CHECK ("role" IN ('VIEWER', 'EDITOR')),

    PRIMARY KEY ("user_id", "folder_id"),

    FOREIGN KEY ("user_id")
        REFERENCES "users" ("id")
        ON DELETE CASCADE,

    FOREIGN KEY ("folder_id")
        REFERENCES "folders" ("id")
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS "idx_user_folder_roles_folder_id"
    ON "user_folder_roles" ("folder_id");

-- Explicit queue-level access grants.
CREATE TABLE IF NOT EXISTS "user_queue_roles" (
    "user_id" TEXT NOT NULL,
    "queue_id" TEXT NOT NULL,
    "role" TEXT NOT NULL
        CHECK ("role" IN ('VIEWER', 'EDITOR')),

    PRIMARY KEY ("user_id", "queue_id"),

    FOREIGN KEY ("user_id")
        REFERENCES "users" ("id")
        ON DELETE CASCADE,

    FOREIGN KEY ("queue_id")
        REFERENCES "queues" ("id")
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS "idx_user_queue_roles_queue_id"
    ON "user_queue_roles" ("queue_id");
