-- Backfill the default "All Queues" folder for any legacy connections once at migration time
-- so FolderRepository::get_all can remain strictly read-only.
INSERT OR IGNORE INTO folders (id, connection_id, user_id, title)
SELECT c.id, c.id, w.user_id, 'All Queues'
FROM connections c
LEFT JOIN workspaces w
  ON w.id = c.workspace_id
WHERE NOT EXISTS (
    SELECT 1
    FROM folders f
    WHERE f.id = c.id
);
