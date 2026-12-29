mod api;
mod bundle;
mod runtime;

use std::{fs, path::Path};

use anyhow::{Context, Result};
use serde::Serialize;

pub use api::print_api_markdown;
pub use bundle::print_bundle_markdown;
pub use runtime::print_markdown;

pub fn write_json<T: Serialize>(report: &T, out_path: &Path) -> Result<()> {
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create directory {}", parent.display()))?;
        }
    }
    let json = serde_json::to_string_pretty(report).context("Failed to serialize report")?;
    fs::write(out_path, format!("{json}\n"))
        .with_context(|| format!("Failed to write {}", out_path.display()))?;
    println!("\nSaved JSON report to {}", out_path.display());
    Ok(())
}

pub(crate) fn fmt_bytes_mb(bytes: Option<u64>) -> String {
    match bytes {
        Some(b) => format!("{:.2} MB", b as f64 / (1024.0 * 1024.0)),
        None => "n/a".to_string(),
    }
}

pub(crate) fn fmt_bytes_kb(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else {
        format!("{:.2} KB", bytes as f64 / 1024.0)
    }
}

pub(crate) fn fmt_opt(val: Option<f64>, decimals: usize, suffix: &str) -> String {
    match val {
        Some(v) => format!("{v:.decimals$}{suffix}"),
        None => "n/a".to_string(),
    }
}
