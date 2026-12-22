//! Job list read path: what the UI calls every time a queue tab is opened
//! or scrolled (`get_jobs_in_queue_service`, no filters, page of 100).
//!
//! Two cases per queue size:
//! - `first_page`: the tab just opened (cursor 0)
//! - `last_page`:  the user scrolled to the end (cursor = size - 100)
//!
//! Run with `scripts/bench/run.sh` (starts the bench Redis first).

#![allow(clippy::expect_used, clippy::unwrap_used)]

mod common;

use std::hint::black_box;

use bullastrator_core::models::job::JobStatus;
use bullastrator_core::services::job::JobService;
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use tokio::runtime::Runtime;

const QUEUE_PREFIX: &str = "jobs-read";
/// One call is ~1.5 ms, 50 samples keep each case under 5 s.
const SAMPLE_SIZE: usize = 50;

fn get_jobs_in_queue(c: &mut Criterion) {
    let runtime = Runtime::new().expect("tokio runtime");
    let connection = common::redis_connection();
    let service = JobService::new(&connection);

    let mut group = c.benchmark_group("get_jobs_in_queue_service");
    group.sample_size(SAMPLE_SIZE);
    for size in common::QUEUE_SIZES {
        let queue = common::queue_name(QUEUE_PREFIX, size);
        runtime.block_on(common::seed_wait_queue(&connection, &queue, size));

        let cases = [("first_page", 0), ("last_page", size - common::PAGE_SIZE)];
        for (case, cursor) in cases {
            group.bench_with_input(BenchmarkId::new(case, size), &cursor, |b, &cursor| {
                b.to_async(&runtime).iter(|| async {
                    let page = service
                        .get_jobs_in_queue_service(
                            queue.clone(),
                            JobStatus::Wait,
                            Vec::new(),
                            cursor,
                            common::PAGE_SIZE,
                        )
                        .await
                        .expect("get jobs");
                    black_box(page)
                });
            });
        }
    }
    group.finish();
}

criterion_group!(benches, get_jobs_in_queue);
criterion_main!(benches);
