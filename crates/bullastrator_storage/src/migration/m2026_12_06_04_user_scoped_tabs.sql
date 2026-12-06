-- Scope tabs by (id, user_id) and track active tab per user via tabs.is_active.
CREATE TABLE IF NOT EXISTS "tabs_v2" (
    "id" TEXT NOT NULL,

    "workspace_id" TEXT NOT NULL,

    "connection_id" TEXT,

    "user_id" TEXT NOT NULL,

    "title" TEXT NOT NULL,

    -- JSON stored as TEXT.
    "params" TEXT NOT NULL,

    "is_active" BOOLEAN NOT NULL DEFAULT 0,
    "is_dirty" BOOLEAN NOT NULL DEFAULT 0,
    "is_pinned" BOOLEAN NOT NULL DEFAULT 0,
    "is_preview" BOOLEAN NOT NULL DEFAULT 0,

    "rank" INTEGER NOT NULL DEFAULT 0,

    "created_at" TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,
    "updated_at" TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,

    PRIMARY KEY ("id", "user_id"),

    FOREIGN KEY ("workspace_id")
        REFERENCES "workspaces" ("id")
        ON DELETE CASCADE,

    FOREIGN KEY ("connection_id")
        REFERENCES "connections" ("id")
        ON DELETE CASCADE,

    FOREIGN KEY ("user_id")
        REFERENCES "users" ("id")
        ON DELETE CASCADE
);

INSERT INTO "tabs_v2" (
    "id",
    "workspace_id",
    "connection_id",
    "user_id",
    "title",
    "params",
    "is_active",
    "is_dirty",
    "is_pinned",
    "is_preview",
    "rank",
    "created_at",
    "updated_at"
)
SELECT
    t."id",
    t."workspace_id",
    t."connection_id",
    COALESCE(
        t."user_id",
        (SELECT w."user_id" FROM "workspaces" w WHERE w."id" = t."workspace_id")
    ),
    t."title",
    t."params",
    CASE
        WHEN EXISTS (
            SELECT 1
            FROM "workspaces" w
            WHERE w."id" = t."workspace_id"
              AND w."active_tab_id" = t."id"
        ) THEN 1
        ELSE 0
    END,
    t."is_dirty",
    t."is_pinned",
    t."is_preview",
    t."rank",
    t."created_at",
    t."updated_at"
FROM "tabs" t
WHERE COALESCE(
    t."user_id",
    (SELECT w."user_id" FROM "workspaces" w WHERE w."id" = t."workspace_id")
) IS NOT NULL;

DROP TABLE "tabs";
ALTER TABLE "tabs_v2" RENAME TO "tabs";

CREATE INDEX IF NOT EXISTS "idx_tabs_workspace_id"
    ON "tabs" ("workspace_id");

CREATE INDEX IF NOT EXISTS "idx_tabs_connection_id"
    ON "tabs" ("connection_id");

CREATE INDEX IF NOT EXISTS "idx_tabs_user_id"
    ON "tabs" ("user_id");

CREATE INDEX IF NOT EXISTS "idx_tabs_workspace_user"
    ON "tabs" ("workspace_id", "user_id");
