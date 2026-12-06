-- Simplify workspace roles to MEMBER and ADMIN.
-- Legacy VIEWER/EDITOR roles on workspace_members become MEMBER, and OWNER becomes ADMIN.
CREATE TABLE IF NOT EXISTS "workspace_members_v2" (
    "workspace_id" TEXT NOT NULL,
    "user_id" TEXT NOT NULL,
    "role" TEXT NOT NULL
        CHECK ("role" IN ('MEMBER', 'ADMIN')),
    "created_at" TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,

    PRIMARY KEY ("workspace_id", "user_id"),

    FOREIGN KEY ("workspace_id")
        REFERENCES "workspaces" ("id")
        ON DELETE CASCADE,

    FOREIGN KEY ("user_id")
        REFERENCES "users" ("id")
        ON DELETE CASCADE
);

INSERT INTO "workspace_members_v2" ("workspace_id", "user_id", "role", "created_at")
SELECT
    "workspace_id",
    "user_id",
    CASE
        WHEN upper(trim("role")) IN ('ADMIN', 'OWNER') THEN 'ADMIN'
        ELSE 'MEMBER'
    END,
    "created_at"
FROM "workspace_members";

DROP TABLE "workspace_members";
ALTER TABLE "workspace_members_v2" RENAME TO "workspace_members";

CREATE INDEX IF NOT EXISTS "idx_workspace_members_user_id"
    ON "workspace_members" ("user_id");

CREATE INDEX IF NOT EXISTS "idx_workspace_members_workspace_id"
    ON "workspace_members" ("workspace_id");
