-- Admin-created accounts start without a password. The admin hands the new user a
-- single-use setup token, which the user exchanges for a password of their own choosing.
-- Only the SHA-256 digest is stored, so a database or backup leak does not hand out
-- usable tokens.

CREATE TABLE IF NOT EXISTS "password_setup_tokens" (
    "id" TEXT NOT NULL PRIMARY KEY,
    "user_id" TEXT NOT NULL,
    "token_hash" TEXT NOT NULL UNIQUE,
    "expires_at" TIMESTAMP NOT NULL,
    "used_at" TIMESTAMP,
    "created_by" TEXT,
    "created_at" TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP,

    FOREIGN KEY ("user_id")
        REFERENCES "users" ("id")
        ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS "idx_password_setup_tokens_user_id"
    ON "password_setup_tokens" ("user_id");

CREATE INDEX IF NOT EXISTS "idx_password_setup_tokens_token_hash"
    ON "password_setup_tokens" ("token_hash");
