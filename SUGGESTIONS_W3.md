# Suggestions, week 3

Reviewed: `main` at `5ee82d9`.

| check | result |
|---|---|
| `cargo test` (core, storage, web) | 10 passed, 0 failed, no job or Redis test |
| `cargo clippy --workspace --all-targets` | 0 errors, **33 warnings** |
| `cargo fmt --all -- --check` | **3 files** not formatted |

None of this blocks your CI today, because CI runs only `cargo check` and `cargo test`.

The base is good: clear layers (web, core, storage), authorization in services, Argon2, hashed session tokens, encrypted Redis passwords, bound SQL parameters, `SCAN` instead of `KEYS`.

This file is about **patterns and simpler code**. Bugs are in `SUGGESTIONS_W3_BUGS.md`.

## Time box and priority order

Numbers are items of this file. `B` and `S` are items of `SUGGESTIONS_W3_BUGS.md`.

| order | when | what | why now |
|---|---|---|---|
| P1 | first, this week | fmt and `clippy --fix` (1), B1, B2, S1, S2, demo (12) | real bugs, and an app you can show |
| P2 | before the next session | 2, 3, CI gate (1), 4, 5, 6, then B3 to B7, S3, S4 | cleaner code you can explain |
| P3 | after | 11, 13, 14, then 7, 8, 9, 15, B8 | production polish |

Quick win, any time: item 10. One small commit per item. If time is short, finish P1 well and stop there.

## Summary

| # | priority | where | what |
|---|---|---|---|
| 1 | high | CI, 3 files | no format and lint gate |
| 2 | high | `driver_registry.rs` | 14 warnings from boxed closures |
| 3 | high | `bullmq_driver_v5.rs` | `retry` and `reprocess` are the same function twice |
| 4 | medium | `controller/job.rs` | same 8 lines in 13 handlers |
| 5 | medium | `services/job.rs` | connection and command choice copied everywhere |
| 6 | medium | `services/connection.rs` | error detected by comparing a message |
| 7 | low | `services/folder.rs` | permission checked twice |
| 8 | low | `utils/keychain.rs` | a race returns an error for nothing |
| 9 | low | several | dead code and misleading names |
| 10 | low | every `Cargo.toml` | shorter workspace dependency syntax |
| 11 | medium | `crates/Cargo.toml` | no shared lint rules |
| 12 | high | repository root | no one-command demo |
| 13 | medium | `server.rs` | HTTP requests are not logged |
| 14 | medium | `server.rs` | stopping the server cuts running requests |
| 15 | low | enums in core and storage | strings written by hand next to enums |

---

## 1. Nothing stops unformatted or warned code

```
your PR ---> CI: check + test ---> green ---> merged
                                   (3 files unformatted, 33 warnings)
```

**Do first**

```
cargo fmt --all
cargo clippy --fix --workspace --all-targets
cargo clippy --workspace --all-targets
```

The second command fixes the mechanical warnings (`&` not needed, `Ok(..?)`, `let _ =` on `()`). Read the diff before the commit.

**Where:** `.github/workflows/ci.yml`, add before the tests:

```yaml
      - run: cargo fmt --all -- --check
      - run: cargo clippy --workspace --all-targets -- -D warnings
```

Add this gate **after** item 2, when the count is 0.

---

## 2. The driver returns closures where a value is enough

```
caller: "give me the keys for queue emails"

today:   add()  -> (script, Box<closure>)  -> closure("bull", "emails") -> Vec
wanted:  add("bull", "emails")             -> (script, Vec)
```

**Where:** `crates/bullastrator_core/src/bull_drivers/driver_registry.rs:17` to `:120`

**Before** (trait)

```rust
fn promote(
    &self,
) -> (
    &'static str,
    Box<dyn Fn(&str, &str) -> Vec<String> + Send + Sync>,
);
```

**After**

```rust
fn promote(&self, prefix: &str, queue_name: &str) -> (&'static str, Vec<String>);
```

**Before** (caller, `services/job.rs`)

```rust
let (script_content, key_gen) = self.bull_driver.promote();
let script = Script::new(script_content);
// inside the loop
let keys = key_gen(&self.prefix, &queue_name);
```

**After**

```rust
// the keys do not depend on the job, so build them once, before the loop
let (script_content, keys) = self.bull_driver.promote(&self.prefix, &queue_name);
let script = Script::new(script_content);
```

Your `add_job_args` already works this way. Apply the same shape to the other methods.

Also in this file: delete the commented methods (git remembers them). `DriverRegistry` is not used anywhere, `JobService` takes `&BullmqV5Driver` directly: delete it until a second version exists.

**Question:** what does `Box<dyn Fn + Send + Sync>` cost compared with a plain method, and when would you really need it?

---

## 3. `retry` and `reprocess` differ by two words

```
retry      keys[2] = failed      ARGV = failedReason, failed
reprocess  keys[2] = completed   ARGV = returnvalue,  completed
everything else: identical, about 80 lines
```

**Where:** `crates/bullastrator_core/src/bull_drivers/bullmq_driver_v5.rs`, `fn retry` and `fn reprocess`

**Before:** two methods, each building 8 keys and 6 arguments.

**After:** one method, the state decides the two words.

```rust
fn move_to_wait(
    &self,
    from: &RetryJobStatus,
    prefix: &str,
    queue_name: &str,
    job_id: &str,
    to_front: bool,
) -> (Vec<String>, Vec<String>) {
    let state = from.redis_key_suffix();
    let result_field = match from {
        RetryJobStatus::Failed => "failedReason",
        RetryJobStatus::Completed => "returnvalue",
    };
    let p = format!("{prefix}:{queue_name}:");
    let keys = vec![
        format!("{p}{job_id}"),
        format!("{p}events"),
        format!("{p}{state}"),
        format!("{p}wait"),
        format!("{p}meta"),
        format!("{p}paused"),
        format!("{p}active"),
        format!("{p}marker"),
    ];
    let push = if to_front { "LPUSH" } else { "RPUSH" };
    let args = [job_id, push, result_field, state, "0", "0"]
        .map(str::to_owned)
        .to_vec();
    (keys, args)
}
```

**What else changes:** `retry_failed_jobs_service` uses `Script::new(REPROCESS_JOB_SCRIPT)` and calls `move_to_wait` in the loop, the `match` on the status disappears.

**Test, written first** (no Redis needed)

```rust
#[test]
fn completed_jobs_move_from_the_completed_set() {
    let (keys, args) = BullmqV5Driver.move_to_wait(
        &RetryJobStatus::Completed, "bull", "emails", "42", false,
    );
    assert_eq!(keys[2], "bull:emails:completed");
    assert_eq!(args[2], "returnvalue");
}
```

---

## 4. Every job handler repeats the same setup

```
list_jobs  get_job  job_logs  add_jobs  ... (13 handlers)
    |         |         |         |
    +--- open Redis (decrypts password) ---> THEN check permission
```

A user without access still makes the server open the Redis connection.

**Where:** `crates/bullastrator_web/src/controller/job.rs`

**Before**

```rust
pub(crate) async fn get_job(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue, job_id)): Path<(String, String, String)>,
    Query(query): Query<JobStatusQuery>,
) -> ApiResult<Json<Option<bullastrator_core::models::job::JobDetails>>> {
    let redis_connection = state.get_redis_connection(&connection_id).await?;
    let s = JobService::for_user(
        &redis_connection,
        &state.connections,
        &user.id,
        ConnectionRole::VIEWER,
    )
    .await?;
    Ok(Json(
        s.get_jobs_by_id_service(queue, job_id, query.status)
            .await?,
    ))
}
```

**After**

```rust
async fn job_service(
    state: &AppState,
    user: &AuthenticatedUser,
    connection_id: &str,
    role: ConnectionRole,
) -> ApiResult<JobService> {
    state
        .connections
        .authorize(connection_id, &user.id, role)
        .await?;
    let redis = state.get_redis_connection(connection_id).await?;
    Ok(JobService::new(&redis))
}

pub(crate) async fn get_job(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path((connection_id, queue, job_id)): Path<(String, String, String)>,
    Query(query): Query<JobStatusQuery>,
) -> ApiResult<Json<Option<bullastrator_core::models::job::JobDetails>>> {
    let service = job_service(&state, &user, &connection_id, ConnectionRole::VIEWER).await?;
    Ok(Json(
        service
            .get_jobs_by_id_service(queue, job_id, query.status)
            .await?,
    ))
}
```

**Question:** could this be an Axum extractor instead of a function? What would you gain?

---

## 5. The same Redis code is copied through the job service

```
pool.get().await.context("Connection Failed!")     x 12
match status { ... ("LRANGE","LLEN") ... }         x 2  (line 78 and 236)
Wait | Active | Paused  = it is a list             x 4
```

**Where:** `crates/bullastrator_core/src/services/job.rs`

**Before**

```rust
let (range_cmd, count_cmd) = match status {
    JobStatus::Wait | JobStatus::Active | JobStatus::Paused => ("LRANGE", "LLEN"),
    JobStatus::Completed | JobStatus::Failed => ("ZREVRANGE", "ZCARD"),
    JobStatus::Delayed | JobStatus::Prioritized => ("ZRANGE", "ZCARD"),
};
```

**After** (in `models/job.rs`, then one call at each place)

```rust
impl JobStatus {
    pub fn is_list(&self) -> bool {
        matches!(self, Self::Wait | Self::Active | Self::Paused)
    }

    pub fn range_and_count_commands(&self) -> (&'static str, &'static str) {
        match self {
            Self::Wait | Self::Active | Self::Paused => ("LRANGE", "LLEN"),
            Self::Completed | Self::Failed => ("ZREVRANGE", "ZCARD"),
            Self::Delayed | Self::Prioritized => ("ZRANGE", "ZCARD"),
        }
    }
}
```

And in `JobService`:

```rust
async fn conn(&self) -> Result<Connection> {
    self.connection_pool
        .pool
        .get()
        .await
        .context("Redis connection failed")
}
```

Same file: `get_job_data` has the same block twice (selected IDs and range) to invoke the script and parse the JSON. Move it into one private function.

---

## 6. An error is recognised by its sentence

```
authorize() -> Err("Connection not found")
get()       -> if error.to_string() == "Connection not found" { Ok(None) }

somebody writes "Connection not found." with a dot  ->  404 case becomes an error
```

**Where:** `crates/bullastrator_core/src/services/connection.rs:259`

You already have `BullastratorError::NotFound` in `error.rs`. Use it.

**Before**

```rust
Err(error) if error.to_string() == "Connection not found" => Ok(None),
Err(error) => Err(error),
```

**After**

```rust
Err(error)
    if matches!(
        error.downcast_ref::<BullastratorError>(),
        Some(BullastratorError::NotFound(_))
    ) =>
{
    Ok(None)
}
Err(error) => Err(error),
```

**What else changes:** `authorize` returns `Err(BullastratorError::NotFound("connection".into()).into())`.

**Next step, not now:** services return `BullastratorError` instead of `anyhow::Result`. Then the `downcast_ref` disappears and the web layer can choose 401, 403, 404 or 500.

---

## 7. Folder permission is checked twice

```
update folder -> folder_for_user: is VIEWER? (query)
              -> authorize:       is EDITOR? (query again)
```

**Where:** `crates/bullastrator_core/src/services/folder.rs:34`, used by `update`, `delete`, `toggle_queue`, `reorder`

**Before**

```rust
async fn folder_for_user(&self, folder_id: &str, user_id: &str) -> Result<Folder> {
    let folder = self
        .repository
        .get_by_id(folder_id)
        .await?
        .context("Folder not found")?;
    self.connections
        .authorize(&folder.connection_id, user_id, ConnectionRole::VIEWER)
        .await?;
    Ok(folder)
}
```

**After**

```rust
async fn folder_for_user(
    &self,
    folder_id: &str,
    user_id: &str,
    role: ConnectionRole,
) -> Result<Folder> {
    let folder = self
        .repository
        .get_by_id(folder_id)
        .await?
        .context("Folder not found")?;
    self.connections
        .authorize(&folder.connection_id, user_id, role)
        .await?;
    Ok(folder)
}
```

`update`, `delete`, `toggle_queue` and `reorder` pass `EDITOR` and lose their second `authorize`.

---

## 8. Two callers at startup can get an error

```
thread A: get() = None -> read keychain -> set(key)  OK
thread B: get() = None -> read keychain -> set(key)  Err "initialized concurrently"
                                                     (the key is there, nothing is wrong)
```

I read this, I did not reproduce it.

**Where:** `crates/bullastrator_core/src/utils/keychain.rs:47`

**Before**

```rust
fn cache_key(key: String) -> Result<String, String> {
    ENCRYPTION_KEY
        .set(key.clone())
        .map_err(|_| "Encryption key was initialized concurrently".to_string())?;
    Ok(key)
}
```

**After**

```rust
fn cache_key(key: String) -> Result<String, String> {
    Ok(ENCRYPTION_KEY.get_or_init(|| key).clone())
}
```

---

## 9. Dead code and names that mislead

```
URL   /connections/{connection_id}/members
code  treats that id as a WORKSPACE id
```

| where | change |
|---|---|
| `bullastrator_web/src/routes/workspace.rs` | member routes become `/workspaces/{workspace_id}/members` (change the frontend calls too) |
| `bullastrator_web/src/middleware.rs` | delete `role_middleware` and `RequiredWorkspaceRole`, nothing uses them |
| `services/job.rs` | `promote_all` says "Successfully retried", it should say "promoted" |
| `services/job.rs` | delete the second `if job_ids.is_empty()` in `delete_all_jobs_in_state_service`, it can never be true |

---

## 10. Workspace dependencies have a shorter form

```
serde = { workspace = true }     ->     serde.workspace = true
```

Same meaning for Cargo, less noise.

**Where:** the 5 `Cargo.toml` files in `crates/*/`

**Before**

```toml
serde = { workspace = true }
serde_json = { workspace = true }
tokio = { workspace = true }
anyhow = { workspace = true }
tracing-subscriber = { workspace = true }
```

**After**

```toml
serde.workspace = true
serde_json.workspace = true
tokio.workspace = true
anyhow.workspace = true
tracing-subscriber.workspace = true
```

When a crate adds something, keep the braces: `tokio = { workspace = true, features = ["net"] }`.

---

## 11. Lint rules live nowhere

```
crates/Cargo.toml  [workspace.lints]   one list of rules
        |
        +--> core      [lints] workspace = true
        +--> storage   [lints] workspace = true
        +--> web       [lints] workspace = true
        +--> cli       [lints] workspace = true
        +--> desktop   [lints] workspace = true
```

Today clippy runs with the defaults only, so `unwrap()` or `println!` can reach production.

**Add** to `crates/Cargo.toml`

```toml
[workspace.lints.rust]
unsafe_code = "forbid"
unused_must_use = "deny"
unreachable_pub = "warn"

[workspace.lints.clippy]
all = { level = "warn", priority = -2 }
pedantic = { level = "warn", priority = -2 }
nursery = { level = "warn", priority = -2 }

unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
todo = "deny"
indexing_slicing = "deny"
dbg_macro = "deny"
print_stdout = "deny"
print_stderr = "deny"
await_holding_lock = "deny"
mod_module_files = "deny"

module_name_repetitions = "allow"
missing_errors_doc = "allow"
must_use_candidate = "allow"
missing_const_for_fn = "allow"
redundant_pub_crate = "allow"
```

**Add** to each of the 5 crate `Cargo.toml`

```toml
[lints]
workspace = true
```

**Add** `crates/clippy.toml`, so tests stay easy to write

```toml
allow-unwrap-in-tests = true
allow-expect-in-tests = true
allow-panic-in-tests = true
allow-indexing-slicing-in-tests = true
```

**What to expect:** I did not run this list on your code. Expect many new messages, and some errors (`mod_module_files` rejects `controller/mod.rs`: rename it to `controller.rs`).

**How to do it:** add the block, run `cargo clippy --workspace --all-targets`, fix the `deny` errors first, then the warnings group by group. If one lint is only noise, set it to `allow` with a comment that says why. Keep `-D warnings` in CI for when the count is 0.

---

## 12. Showing the app takes too much setup

```
interviewer: "can you show me?"
today:  start a Redis -> create queues -> find a way to make jobs fail
wanted: docker compose up -d && node demo/seed.mjs -> open the app
```

**Add** `compose.yaml`

```yaml
services:
  redis:
    image: redis:7-alpine
    ports:
      - "127.0.0.1:6379:6379"
```

**Add** `demo/seed.mjs` (run `npm install -D bullmq` once)

```js
import { Queue, Worker } from "bullmq";

const connection = { host: "127.0.0.1", port: 6379 };
const queue = new Queue("emails", { connection });

for (let index = 0; index < 30; index++) {
  await queue.add("send-email", { index });
}

const worker = new Worker(
  "emails",
  async (job) => {
    if (job.data.index % 3 === 0) throw new Error("SMTP timeout");
  },
  { connection },
);

worker.on("drained", async () => {
  await worker.close();
  await queue.add("send-email", { index: 100 });
  await queue.add("send-later", {}, { delay: 3_600_000 });
  await queue.close();
});
```

Result: completed, failed, waiting and delayed jobs. I did not run this script, check it once.

Then add these two commands to the README.

---

## 13. A request leaves no trace

```
browser -> POST .../jobs/retry -> 400
terminal: which route? how long? which status?
```

**Where:** `crates/bullastrator_web/src/server.rs`

**Before**

```rust
axum::serve(listener, router(state).layer(cors)).await?;
```

**After**

```rust
use tower_http::trace::TraceLayer;

let app = router(state).layer(cors).layer(TraceLayer::new_for_http());
axum::serve(listener, app).await?;
```

**What else changes:** in `crates/bullastrator_web/Cargo.toml`, `tower-http` needs `features = ["cors", "trace"]`. Add `tower_http=debug` to the default filter in `main.rs`.

**Question:** why must you never log the request body of `/auth/login`?

---

## 14. Ctrl+C cuts the work in the middle

```
retry all: 600 of 1000 done -> Ctrl+C -> process dies, 400 left, no answer sent
graceful:  stop accepting new requests -> finish running ones -> exit
```

**Where:** `crates/bullastrator_web/src/server.rs`, used by both the web binary and the CLI

**After** (builds on item 13)

```rust
axum::serve(listener, app)
    .with_graceful_shutdown(shutdown_signal())
    .await?;

async fn shutdown_signal() {
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!(%error, "cannot listen for Ctrl+C");
        std::future::pending::<()>().await;
    }
}
```

**What else changes:** the web crate needs the tokio `signal` feature: `tokio = { workspace = true, features = ["signal"] }`.

Do B1 first: a request that loops forever would also block the shutdown.

**Question:** Docker stops a container with `SIGTERM`, not Ctrl+C. How do you wait for both? Look at `tokio::select!`.

---

## 15. Let `strum` write the enum strings

```
today:   enum JobStatus  +  match with 7 strings written by hand
wanted:  enum JobStatus  ->  strum generates the strings
```

You already use `strum_macros` in storage. I did not compile the code below.

### a) Redis key suffixes

**Where:** `crates/bullastrator_core/src/models/job.rs`, add `strum_macros.workspace = true` to the core `Cargo.toml`.

**Before**

```rust
impl JobStatus {
    pub fn redis_key_suffix(&self) -> &str {
        match self {
            JobStatus::Wait => "wait",
            JobStatus::Active => "active",
            // ... 5 more lines
        }
    }
}
```

**After** (the method stays, so no caller changes)

```rust
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, strum_macros::IntoStaticStr)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum JobStatus {
    // same variants
}

impl JobStatus {
    pub fn redis_key_suffix(&self) -> &'static str {
        self.into()
    }
}
```

Same change for `RetryJobStatus`. Write a test that checks every suffix **before** the change: a wrong string means a wrong Redis key.

In `services/job.rs`, one `match` sends `Paused` to `"wait"`. It is a different rule, keep it.

### b) Role names

**Where:** `models/connection.rs` and `models/workspace_members.rs` in storage.

```rust
// before
#[strum(to_string = "EDITOR")]
EDITOR,

// after: Display already prints the variant name
EDITOR,
```

Keep your `FromStr`: it trims, ignores case and returns your own error. `strum` would not make it simpler.

### c) Global role

**Where:** `middleware.rs` (web) and `services/workspace.rs` (core) both write `"GLOBAL_ADMIN"` and `"USER"`.

**Add** in the storage models

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum_macros::Display)]
#[strum(serialize_all = "SCREAMING_SNAKE_CASE")]
pub enum GlobalRole {
    GlobalAdmin,
    User,
}
```

Then use `GlobalRole::GlobalAdmin.to_string()` in both places.

**Question:** your variants are `EDITOR` and `ADMIN`, Rust style is `Editor` and `Admin`. If you rename them, which `serde` and `strum` attributes keep the same strings in the API and the database?
