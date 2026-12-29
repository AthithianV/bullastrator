use super::fmt_opt;
use crate::models::ApiBenchReport;

pub fn print_api_markdown(report: &ApiBenchReport) {
    println!(
        "_Platform: `{}/{}` | Binary: `{}` | Redis: `{}` | Queues: `{}` × `{}` jobs (`{} B` payload) | Seed: `{:.1} ms` | Redis mem: `{}` | `c={}`, `{:.1}s`/scenario_\n",
        report.os,
        report.arch,
        report.version,
        report.redis_mode,
        report.queues,
        report.jobs_per_queue,
        report.payload_bytes,
        report.seed_ms,
        fmt_opt(report.redis_used_memory_mb, 2, " MB"),
        report.concurrency,
        report.duration_s,
    );

    println!("## Authenticated & Redis-Backed HTTP API\n");
    println!(
        "| Scenario | Method | RPS | ok / err | p50 | p95 | p99 | Redis calls | Redis ms | Slowlog |",
    );
    println!("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |");
    for s in &report.scenarios {
        println!(
            "| {} | `{}` | {:.1} | {} / {} | {:.3} ms | {:.3} ms | {:.3} ms | {} | {:.1} | {} |",
            s.name,
            s.method,
            s.load.rps,
            s.load.requests_ok,
            s.load.requests_err,
            s.load.p50_ms,
            s.load.p95_ms,
            s.load.p99_ms,
            s.redis_calls,
            s.redis_usec as f64 / 1000.0,
            s.slowlog_entries,
        );
    }

    println!("\n## Top Redis Commands by Scenario\n");
    println!("| Scenario | Commands (`calls`, `µs/call`) |");
    println!("| --- | --- |");
    for s in &report.scenarios {
        if s.top_commands.is_empty() {
            println!("| {} | _(none)_ |", s.name);
            continue;
        }
        let summary = s
            .top_commands
            .iter()
            .map(|c| format!("`{}` ({}, {:.1}µs)", c.command, c.calls, c.usec_per_call))
            .collect::<Vec<_>>()
            .join(", ");
        println!("| {} | {summary} |", s.name);
    }
}
