-- Ensure at least one GLOBAL_ADMIN exists when users are already present
-- (e.g., databases that had multiple users prior to m2026_11_08_01).
UPDATE "users"
SET "role" = 'GLOBAL_ADMIN'
WHERE "id" = (
    SELECT "id"
    FROM "users"
    ORDER BY "created_at" ASC, "rowid" ASC
    LIMIT 1
)
  AND NOT EXISTS (
      SELECT 1
      FROM "users"
      WHERE "role" = 'GLOBAL_ADMIN'
  );
