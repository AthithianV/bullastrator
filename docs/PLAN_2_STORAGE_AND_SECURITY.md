# Plan 2: Why SQLite, Hashed Sessions Over JWTs, and Keeping Redis Passwords Safe

> Status: **✅ done** · Living architecture notes for `crates/bullastrator_storage/` & `crates/bullastrator_core/src/utils/`

Every queue manager needs somewhere to store connection profiles, workspaces,
folders, tabs, and — once web mode enters the picture — users and permissions.
The catch with Bullastrator is that it runs in two very different worlds: as a
local desktop app on a developer's laptop, and as a self-hosted web server on a
Linux VM. Our storage and security layer had to feel effortless in both.

---

## Why SQLite Instead of PostgreSQL

For a web backend, PostgreSQL is usually the automatic answer. For Bullastrator,
requiring Postgres would have been a non-starter. You cannot ask someone
downloading a desktop GUI to install and maintain a database daemon just to
save their Redis connection list, and even on a server, one of Bullastrator's
biggest strengths is running as a single binary (`bullastrator start`) with zero
external dependencies.

So `bullastrator_storage` uses **embedded SQLite via `sqlx`**, paired with
forward-only raw SQL migrations compiled straight into the binary (`include_str!`)
and tracked in a `schema_migrations` table. Launch the desktop app or boot the
CLI on a fresh VM, and `bullastrator.db` is created and migrated automatically.
Backing up the whole server is literally copying a file.

### The honest limit: horizontal scaling

SQLite's single-writer lock and local filesystem storage mean `bullastrator_web`
is built for **one server process per database**. You can handle plenty of
concurrent team users on one node, because actual queue traffic goes straight
to Redis, not SQLite. What you *cannot* do is point two stateless web replicas behind a load balancer at the same `bullastrator.db` over a network share without risking lock contention or corruption. Moving to multi-replica HA later would mean putting a Postgres implementation behind the `bullastrator_storage` repositories.

---

## Hashed Session Tokens Instead of JWTs

When we added multi-user login for web mode, stateless JWTs were tempting —
no session table, no DB check per request. We passed on them and went with
**opaque UUID v4 bearer tokens in an HTTP-only `session` cookie (`SameSite=Lax`),
storing only the SHA-256 hash in SQLite**.

Why? Three practical reasons:

1. **Instant revocation actually works.** If an admin removes a user or revokes
   access, or a user clicks logout, marking `revoked_at` in SQLite kills the
   session on the very next request. With JWTs, you either wait out the expiry
   window or build a stateful blocklist — at which point you've rebuilt a session
   table anyway.
2. **Database backups stay safer.** Because `sessions.token_hash` only stores the
   SHA-256 digest of the token, someone who reads a backup of `bullastrator.db`
   still cannot impersonate logged-in users.
3. **Less operational baggage.** No JWT signing-key rotation or clock-skew edge
   cases across single-node deployments.

The trade-off is that `auth_middleware` runs a fast SQLite lookup on each
authenticated request. On a local SSD with SQLite that's sub-millisecond, though
a future multi-node architecture would want an in-memory or Redis session cache
in front of it.

For account passwords themselves, `UserService` uses **Argon2** with random
`OsRng` salts so offline brute-forcing remains expensive even if a DB file leaks.

---

## Encrypting Redis Passwords (and Why Keychain-Only Broke on VMs)

Storing Redis passwords in plaintext inside `bullastrator.db` was never an
option. Every saved password is encrypted with **AES-256-GCM** (`enc:v1:`
prefix plus a random 12-byte `OsRng` nonce), and legacy plaintext rows are
quietly upgraded to encrypted form the first time they are read.

Getting the *encryption key* itself right took an important lesson:

- On **Desktop**, Bullastrator checks `BULLASTRATOR_ENCRYPTION_KEY` first, and
  otherwise generates and stores a 32-byte base64 key in the native **OS
  keychain** (`keyring` crate).
- When we brought that exact logic to **headless Linux VMs**, it broke. Headless
  servers usually don't have an unlocked `dbus-secret-service` keyring, and
  Linux kernel `keyutils` wipes keys on reboot. Restart your VM, and every
  saved Redis password became unreadable.

That led to the headless key-file flow (`initialize_encryption_key_from_file`):
check **`BULLASTRATOR_ENCRYPTION_KEY`** in the environment first (ideal for
Vault, Docker, or `systemd` secret injection), and otherwise load or generate a
`0600` **`encryption.key`** file right next to `config.json`. Once resolved, the
key stays cached in a process-wide `OnceLock`.

### What happens if the key is lost?

There is no backdoor or recovery key derived from the database. If both
`encryption.key` (or the desktop keychain entry) and `BULLASTRATOR_ENCRYPTION_KEY`
are lost without a backup, existing `enc:v1:` Redis passwords in `bullastrator.db`
are **permanently unrecoverable**. Your workspaces, folders, and connection
hosts stay intact, and you simply re-enter the Redis password on each affected
connection.
