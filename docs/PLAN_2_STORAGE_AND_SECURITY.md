# Plan 2: Storage & Security

Status: **✅ done** (living baseline in `crates/bullastrator_storage/` and `crates/bullastrator_core/src/utils/`)

SQLite persistence, forward-only schema migrations, credential encryption at rest,
and password/session cryptography shared across Desktop, Web, and CLI.

## Architecture & Boundaries

- **`bullastrator_storage`**: Owns the `SqlitePool`, `schema_migrations` runner,
  SQLite models, and repositories (`user`, `user_role`, `workspace`,
  `connection`, `folder`, `queue`, `tab`).
- **Encryption (`bullastrator_core/src/utils/crypto.rs`, `keychain.rs`)**:
  Encrypts Redis connection passwords with AES-256-GCM (`enc:v1:` prefix + 12-byte
  random nonce + ciphertext).
- **Key resolution**: Uses `BULLASTRATOR_ENCRYPTION_KEY` (base64 32-byte key) if
  provided, persistent `encryption.key` (`0600`) for headless CLI/VM runs, or
  the OS keyring (`keyring` crate) for desktop runs.

## Feature Milestones

### M1: SQLite Engine & Migrations
- [x] Default platform data path resolution (`default_database_path()` -> `bullastrator/bullastrator.db`) and custom `initialize_database_at(path)`
- [x] Idempotent migration runner tracking applied versions in `schema_migrations` (`m2026_10_20_01_migration_table`)
- [x] Core schema (`m2026_10_04_01_init.sql`): `users`, `sessions`, `workspaces`, `workspace_members`, `connections`, `folders`, `queues`, `tabs`
- [x] Sort ordering (`m2026_10_20_02_add_sort_order.sql`) and default folder backfill (`m2026_12_12_01_ensure_default_folders.sql`)
- [x] RBAC & user-scoped tab migrations (`m2026_11_08_01`, `m2026_11_16_01`, `m2026_12_06_01`..`04`)

### M2: Repository Layer
- [x] Workspace repository with member CRUD and `check_permission`
- [x] Connection repository with active-workspace scoping and sort order
- [x] Folder & queue repositories with per-connection default folder guarantees
- [x] User-scoped tab repository (`(id, user_id)` ownership + `is_active`)
- [x] User & `UserRoleRepository` with paginated queries and transactional workspace-removal cascade

### M3: Credential Encryption at Rest
- [x] AES-256-GCM encryption/decryption with `enc:v1:` versioning (`encrypt_password`, `decrypt_password`)
- [x] Automatic encryption-on-read migration (`ensure_encryption`) for legacy plaintext passwords
- [x] Desktop OS keychain integration (`com.bullastrator.desktop`) via `keyring`
- [x] Headless key-file initialization (`initialize_encryption_key_from_file`, mode `0600`) and `BULLASTRATOR_ENCRYPTION_KEY` override

### M4: Authentication Cryptography
- [x] Email normalization and password strength validation (`UserService`)
- [x] Argon2 password hashing with random `OsRng` salt
- [x] UUID v4 session token generation stored as SHA-256 `token_hash` with 30-day TTL and revocation (`revoked_at`)

## Key Files

- [`crates/bullastrator_storage/src/lib.rs`](../crates/bullastrator_storage/src/lib.rs)
- [`crates/bullastrator_storage/src/migration/mod.rs`](../crates/bullastrator_storage/src/migration/mod.rs)
- [`crates/bullastrator_core/src/utils/crypto.rs`](../crates/bullastrator_core/src/utils/crypto.rs)
- [`crates/bullastrator_core/src/utils/keychain.rs`](../crates/bullastrator_core/src/utils/keychain.rs)
