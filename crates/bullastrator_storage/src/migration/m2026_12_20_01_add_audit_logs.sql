CREATE TABLE IF NOT EXISTS audit_logs (
    id              TEXT PRIMARY KEY,
    workspace_id    TEXT,
    user_id         TEXT,
    user_email      TEXT NOT NULL,
    connection_id   TEXT,
    connection_name TEXT,
    queue_name      TEXT,
    action          TEXT NOT NULL,
    resource_type   TEXT NOT NULL,
    resource_id     TEXT,
    summary         TEXT NOT NULL,
    metadata        TEXT,
    source          TEXT NOT NULL,
    created_at      INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_audit_logs_workspace_created
    ON audit_logs (workspace_id, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_audit_logs_queue_created
    ON audit_logs (connection_id, queue_name, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_audit_logs_action_created
    ON audit_logs (action, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_audit_logs_user_created
    ON audit_logs (user_id, created_at DESC);
