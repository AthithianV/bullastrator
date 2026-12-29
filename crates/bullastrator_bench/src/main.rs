mod benchmarks;
mod cli;
mod collectors;
mod models;
mod net;
mod report;
mod server;

use anyhow::Result;
use clap::Parser;

use crate::cli::{Args, Mode, Target};

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let release_dir = server::resolve_release_dir();

    match args.mode {
        Mode::Runtime => {
            let report = match args.target {
                Target::Selfhosted => {
                    benchmarks::runtime::run_selfhosted(&args, &release_dir).await?
                }
                Target::Desktop => benchmarks::runtime::run_desktop(&args, &release_dir).await?,
            };
            report::print_markdown(&report);
            if let Some(json_path) = &args.json {
                report::write_json(&report, json_path)?;
            }
        }
        Mode::Api => {
            let binary = server::resolve_selfhosted_binary(args.binary.as_deref(), &release_dir)?;
            let report = benchmarks::api::run(benchmarks::api::ApiBenchConfig {
                binary: &binary,
                rust_log: &args.rust_log,
                redis_host: args.redis_host.as_deref(),
                redis_port: args.redis_port,
                queues: args.queues,
                jobs_per_queue: args.jobs_per_queue,
                payload_bytes: args.payload_bytes,
                duration_s: args.active_seconds,
                concurrency: args.concurrency,
            })
            .await?;
            report::print_api_markdown(&report);
            if let Some(json_path) = &args.json {
                report::write_json(&report, json_path)?;
            }
        }
        Mode::Bundle => {
            let build_dir = args
                .build_dir
                .unwrap_or_else(server::resolve_default_build_dir);
            let report = benchmarks::bundle::analyze_build_dir(&build_dir, args.top)?;
            report::print_bundle_markdown(&report);
            if let Some(json_path) = &args.json {
                report::write_json(&report, json_path)?;
            }
        }
    }

    Ok(())
}
