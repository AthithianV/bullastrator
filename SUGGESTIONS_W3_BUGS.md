# Suggestions, week 3: bugs and security

Reviewed: `main` at `5ee82d9`.

**How sure:** I found these by reading the Rust code and the Lua scripts. I did **not** run them against a real Redis. Write the test first and confirm each one.

**Private file:** the repository is public and the security part describes open problems. Do not commit it before they are fixed.

## Time box

- Do first: B1, B2, S1, S2.
- Then: the other bugs, one commit each, with a test.

## Summary

| # | priority | where | what |
|---|---|---|---|
| B1 | high | `services/job.rs` | retry all, promote all, delete all can loop forever |
| B2 | high | `services/job.rs:564` | a mixed batch loses delay and priority |
| S1 | high | `routes/connection.rs` | any registered user can make the server connect anywhere |
| S2 | high | `services/connection.rs:280` | stored Redis password can be sent to a new host |
| B3 | medium | `repositories/workspace.rs` | saving a workspace with its own name fails |
| B4 | medium | `controller/connection.rs` | deleted connection stays open in cache |
| B5 | medium | workspace and folder create | two writes, no transaction |
| B6 | medium | `services/workspace.rs` | the last admin can be removed |
| B7 | medium | `services/job.rs:242` | `jobs/data` has no upper limit |
| S3 | medium | `controller/user.rs` | session cookie and login |
| S4 | medium | `controller/mod.rs` | every error is a 400 with the internal message |
| B8 | low | `services/job.rs:524` | total forgets `prioritized` |

---

## B1. "All" actions can loop forever

```
delete all "active"            ZSET/LIST active = [job 7 (locked by a worker)]
  read first 1000 -> [7]
  remove 7        -> returns 0 (locked), job stays
  read first 1000 -> [7]       ... forever, the request never ends
```

Same shape for retry all (workers fail the jobs again while you retry, or an ID whose job hash is gone) and promote all.

**Where:** `retry_all_failed_jobs_service`, `promote_all_jobs_service`, `delete_all_jobs_in_state_service`

**Before**

```rust
loop {
    let job_ids: Vec<String> = redis_conn.zrange(&failed_key, 0, chunk_size - 1).await?;

    if job_ids.is_empty() {
        break;
    }

    let _ = self
        .retry_failed_jobs_service(
            queue_name.clone(),
            job_ids.clone(),
            strategy.clone(),
            &retry_job_status,
        )
        .await?;

    total_retried += job_ids.len();
}
```

**After** (only handle what existed when the user clicked, count real successes, stop without progress)

```rust
let mut remaining: usize = redis_conn.zcard(&failed_key).await?;
let mut total_retried = 0;

while remaining > 0 {
    let take = remaining.min(1000);
    let job_ids: Vec<String> = redis_conn
        .zrange(&failed_key, 0, take as isize - 1)
        .await?;

    if job_ids.is_empty() {
        break;
    }
    remaining = remaining.saturating_sub(job_ids.len());

    let results = self
        .retry_failed_jobs_service(
            queue_name.clone(),
            job_ids,
            strategy.clone(),
            retry_job_status,
        )
        .await?;
    let succeeded = results.iter().filter(|code| *code == "1").count();

    if succeeded == 0 {
        break;
    }
    total_retried += succeeded;
}
```

**What else changes:** success code is `1` for retry and remove, `0` for promote. For delete on a list state use `llen` and `lrange`.

**Test:** with a real Redis, add one active job with a lock key, call delete all on `active` inside `tokio::time::timeout(Duration::from_secs(5), ..)`. It times out today.

---

## B2. A batch uses the first job's type for everyone

```
batch = [ job A (no delay), job B (delay 1 hour) ]
script chosen from A = add
result: B runs NOW
```

**Where:** `add_job_to_queue_service`, `services/job.rs:564`

**Before**

```rust
let first_job_opts = &jobs[0].opts;
let (script_content, key_gen) = if first_job_opts.delay.unwrap_or(0) > 0 {
    self.bull_driver.add_delayed()
} else if first_job_opts.priority.unwrap_or(0) > 0 {
    self.bull_driver.add_prioritized()
} else {
    self.bull_driver.add()
};
```

**After** (choose inside the `for job in chunk` loop)

```rust
let (script_content, key_gen) = if job.opts.delay.unwrap_or(0) > 0 {
    self.bull_driver.add_delayed()
} else if job.opts.priority.unwrap_or(0) > 0 {
    self.bull_driver.add_prioritized()
} else {
    self.bull_driver.add()
};
```

**What else changes:** load the three scripts once before the loop (`load_async`), and build `keys` per job.

**Test:** add the batch above, check that the delayed set has 1 job and the wait list has 1 job.

---

## B3. A workspace cannot be saved with its own name

```
workspace "Prod", change only the color, the form sends name = "Prod"
check: does any workspace have name "Prod"?  yes (itself)  ->  "already exists"
```

**Where:** `bullastrator_storage/src/repositories/workspace.rs:81`, called at `:320`

**Before**

```sql
SELECT 1 FROM workspaces WHERE LOWER(name) = LOWER(?)
```

**After** (in `update`; `create` keeps the query above)

```sql
SELECT 1 FROM workspaces WHERE LOWER(name) = LOWER(?) AND id != ?
```

**Test:** create "Prod", update it with name "Prod" and a new color, expect `Ok`.

---

## B4. A deleted connection stays in the cache

```
update connection -> invalidate_connection()  yes
delete connection -> invalidate_connection()  no  -> pool with credentials stays in memory
```

**Where:** `bullastrator_web/src/controller/connection.rs:56`

**Before**

```rust
pub(crate) async fn delete(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(connection_id): Path<String>,
) -> ApiResult<Json<u64>> {
    Ok(Json(
        state.connections.delete(&connection_id, &user.id).await?,
    ))
}
```

**After**

```rust
pub(crate) async fn delete(
    State(state): State<AppState>,
    Extension(user): Extension<AuthenticatedUser>,
    Path(connection_id): Path<String>,
) -> ApiResult<Json<u64>> {
    let deleted = state.connections.delete(&connection_id, &user.id).await?;
    state.invalidate_connection(&connection_id).await;
    Ok(Json(deleted))
}
```

**What else changes:** deleting a workspace removes its connections, invalidate each of them too.

---

## B5. Two writes that must succeed together

```
INSERT workspace   OK
INSERT member      fails  ->  a workspace that nobody can open

INSERT folder      OK
INSERT tab         fails  ->  user sees an error, the folder exists anyway
```

**Where:** workspace `create` in the repository, `FolderService::create`

**Pattern**

```rust
let mut transaction = self.pool.begin().await?;
sqlx::query(INSERT_WORKSPACE).execute(&mut *transaction).await?;
sqlx::query(INSERT_MEMBER).execute(&mut *transaction).await?;
transaction.commit().await?;
```

**Question:** what happens to the first insert if the second `?` returns early?

---

## B6. A workspace can lose its last admin

```
only admin: you  ->  remove yourself (or set yourself MEMBER)  ->  0 admins
```

**Where:** `update_member` and `remove_member` in `services/workspace.rs`

**Fix:** if the target is an admin and the admin count is 1, return a `Validation` error. Count and write in the same transaction.

**Test:** one admin removes themself, expect `Err`.

---

## B7. `jobs/data` accepts any range

```
POST jobs/data { "start": 0, "end": 2000000000 }
-> millions of Redis calls, everything kept in one Vec
```

**Where:** `get_job_data`, `services/job.rs:242`

**Before**

```rust
let start = start_opt.unwrap_or(0);
let end = end_opt.unwrap_or(start + 99);
```

**After**

```rust
const MAX_EXPORT_JOBS: i32 = 10_000;

let start = start_opt.unwrap_or(0).max(0);
let last_allowed = start.saturating_add(MAX_EXPORT_JOBS - 1);
let end = end_opt
    .unwrap_or_else(|| start.saturating_add(99))
    .min(last_allowed);
```

---

## B8. `total` is wrong with prioritized jobs

```
wait 0, prioritized 5  ->  total shows 0
```

**Where:** `services/job.rs:524`

```rust
// before
let total = wait + active + completed + failed + delayed + paused;
// after
let total = wait + active + completed + failed + delayed + paused + prioritized;
```

---

## S1. Connection test is open to every account

```
anyone -> register -> POST /connections/redis/test { host: "10.0.0.5", port: 22 }
the server connects there and tells you what happened
```

The server listens on `127.0.0.1` today, so the risk grows the day you deploy it.

**Where:** `/connections/redis/test` and `/connections/redis/version`

**Fix:** require the same role as "create connection" before any network call. Also consider closing registration after the first user (invite only).

---

## S2. The stored password follows the new host

```
connection: host = redis.company.com, password = stored
admin PATCH { host: "attacker.example" }   (no password in the request)
next use: server sends the stored password to attacker.example
```

**Where:** `ConnectionService::update`, `services/connection.rs:280`

**Fix:** if `host`, `port` or `username` changes and the request has no password, refuse.

```rust
let changes_target =
    request.host.is_some() || request.port.is_some() || request.username.is_some();

if changes_target && request.password.is_none() {
    anyhow::bail!("Enter the password again to change the server");
}
```

Compare with the stored values if your form always sends all fields.

---

## S3. Session cookie and login

```
cookie: HttpOnly yes, SameSite yes, Secure NO, expiry NO
token also returned in the JSON body, so any script on the page can read it
login: unlimited attempts
```

**Where:** `session_cookie` in `controller/user.rs`

**Before**

```rust
fn session_cookie(token: &str) -> Cookie<'static> {
    Cookie::build(("session", token.to_owned()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .build()
}
```

**After**

```rust
fn session_cookie(token: &str) -> Cookie<'static> {
    Cookie::build(("session", token.to_owned()))
        .path("/")
        .http_only(true)
        .secure(true)
        .same_site(SameSite::Lax)
        .max_age(time::Duration::days(SESSION_DAYS))
        .build()
}
```

`time` must be added to the web crate dependencies. `SESSION_DAYS` must match the session expiry in the database. Then remove the token from the web response body, and add a rate limit on `/auth/login`.

---

## S4. All errors look the same and say too much

```
database is down   ->  400 "database error: <internal details>"
no permission      ->  400
not found          ->  400
```

**Where:** `ApiError::into_response`, `controller/mod.rs:35`

**Fix:** after item 6 of `SUGGESTIONS_W3.md`, match on `BullastratorError`: `Authentication` 401, `NotFound` 404, `Validation` 400, everything else 500 with a generic message, and log the detail with `tracing::error!`.

---

## Next: tests with a real Redis

None of the job actions is tested today. Start a Redis in the tests (`testcontainers` or a CI service) and cover B1 and B2 first.

**Interview angle:** "I found that my bulk delete could loop forever on locked jobs, here is the test and the fix" is a very good story to tell.
