//! Shared setup for the Criterion benches: Redis pool, seeding, cleanup.
//!
//! The benches talk to a dedicated Redis started by `scripts/bench/run.sh`
//! (port 6390, see `docker-compose.bench.yml`), never to your dev Redis on 6379,
//! because seeding deletes every key under `BENCH_PREFIX`.

#![allow(clippy::expect_used, clippy::unwrap_used, dead_code)]

use bullastrator_core::models::job::{AddJobModel, JobOptions};
use bullastrator_core::services::RedisConnection;
use bullastrator_core::services::job::JobService;
use deadpool_redis::{Config as RedisConfig, Runtime};
use redis::AsyncCommands;
use serde_json::json;

pub const BENCH_REDIS_URL_ENV: &str = "BENCH_REDIS_URL";
pub const DEFAULT_BENCH_REDIS_URL: &str = "redis://127.0.0.1:6390";
pub const BENCH_PREFIX: &str = "bench";
pub const BENCH_CONNECTION_ID: &str = "bench-connection";

/// Queue sizes every bench runs against. The interesting question is not
/// "how fast is it" but "does it stay flat when the queue grows 100x".
pub const QUEUE_SIZES: [usize; 3] = [1_000, 10_000, 100_000];

/// Same page size as the UI job list.
pub const PAGE_SIZE: usize = 100;

const SEED_BATCH_SIZE: usize = 5_000;
const PAYLOAD_ITEMS: usize = 5;
const SCAN_COUNT: usize = 1_000;

pub fn redis_connection() -> RedisConnection {
    let url =
        std::env::var(BENCH_REDIS_URL_ENV).unwrap_or_else(|_| DEFAULT_BENCH_REDIS_URL.to_string());
    let pool = RedisConfig::from_url(url)
        .create_pool(Some(Runtime::Tokio1))
        .expect("create bench Redis pool");
    RedisConnection::new(pool, BENCH_CONNECTION_ID, BENCH_PREFIX)
}

pub fn queue_name(prefix: &str, size: usize) -> String {
    format!("{prefix}-{size}")
}

/// Seeds `size` waiting jobs through the real `add_job_to_queue_service`
/// (BullMQ Lua add script), so the data has exactly the shape BullMQ writes.
/// Skips the work when the queue already holds `size` jobs from a previous run.
pub async fn seed_wait_queue(connection: &RedisConnection, queue: &str, size: usize) {
    let mut conn = connection.pool.get().await.expect("Redis connection");
    let wait_key = format!("{BENCH_PREFIX}:{queue}:wait");
    let current: usize = conn.llen(&wait_key).await.expect("LLEN wait");
    if current == size {
        return;
    }
    delete_queue_keys(&mut conn, queue).await;
    drop(conn);

    let service = JobService::new(connection);
    let mut seeded = 0;
    while seeded < size {
        let batch = SEED_BATCH_SIZE.min(size - seeded);
        let jobs = (seeded..seeded + batch).map(sample_job).collect();
        service
            .add_job_to_queue_service(queue.to_string(), jobs)
            .await
            .expect("seed jobs");
        seeded += batch;
    }
}

async fn delete_queue_keys(conn: &mut deadpool_redis::Connection, queue: &str) {
    let pattern = format!("{BENCH_PREFIX}:{queue}:*");
    let mut cursor: u64 = 0;
    loop {
        let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
            .arg(cursor)
            .arg("MATCH")
            .arg(&pattern)
            .arg("COUNT")
            .arg(SCAN_COUNT)
            .query_async(&mut **conn)
            .await
            .expect("SCAN bench keys");
        if !keys.is_empty() {
            let _: () = conn.del(keys).await.expect("DEL bench keys");
        }
        if next == 0 {
            break;
        }
        cursor = next;
    }
}

/// A payload close to a real job: an id, an email and a few line items.
fn sample_job(index: usize) -> AddJobModel {
    let items: Vec<_> = (0..PAYLOAD_ITEMS)
        .map(|item| json!({ "sku": format!("SKU-{item}"), "quantity": item + 1 }))
        .collect();
    AddJobModel {
        name: "send-invoice".to_string(),
        data: json!({
            "userId": index,
            "email": format!("user{index}@example.com"),
            "items": items,
        }),
        opts: JobOptions {
            priority: None,
            delay: None,
            attempts: None,
            backoff: None,
            timeout: None,
            remove_on_complete: None,
            remove_on_fail: None,
            stack_trace_limit: None,
        },
    }
}
