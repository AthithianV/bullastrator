use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use flate2::{Compression, write::GzEncoder};

use crate::models::{BundleAsset, BundleReport};

pub fn analyze_build_dir(build_dir: &Path, top_n: usize) -> Result<BundleReport> {
    if !build_dir.is_dir() {
        bail!(
            "Frontend build directory not found: {} (run `npm run build` first or pass --build-dir)",
            build_dir.display(),
        );
    }

    let mut files = Vec::new();
    collect_files(build_dir, &mut files)?;

    let mut js_raw = 0_u64;
    let mut js_gz = 0_u64;
    let mut css_raw = 0_u64;
    let mut css_gz = 0_u64;
    let mut html_raw = 0_u64;
    let mut html_gz = 0_u64;
    let mut other_raw = 0_u64;
    let mut other_gz = 0_u64;
    let mut assets = Vec::new();

    for path in files {
        let bytes =
            fs::read(&path).with_context(|| format!("Failed to read {}", path.display()))?;
        let raw_bytes = bytes.len() as u64;
        let gzip_bytes = gzip_size(&bytes)?;
        let kind = classify(&path);
        let rel = path
            .strip_prefix(build_dir)
            .unwrap_or(&path)
            .display()
            .to_string();

        match kind {
            "js" => {
                js_raw = js_raw.saturating_add(raw_bytes);
                js_gz = js_gz.saturating_add(gzip_bytes);
            }
            "css" => {
                css_raw = css_raw.saturating_add(raw_bytes);
                css_gz = css_gz.saturating_add(gzip_bytes);
            }
            "html" => {
                html_raw = html_raw.saturating_add(raw_bytes);
                html_gz = html_gz.saturating_add(gzip_bytes);
            }
            _ => {
                other_raw = other_raw.saturating_add(raw_bytes);
                other_gz = other_gz.saturating_add(gzip_bytes);
            }
        }

        assets.push(BundleAsset {
            path: rel,
            kind: kind.to_string(),
            raw_bytes,
            gzip_bytes,
        });
    }

    assets.sort_by_key(|a| std::cmp::Reverse(a.raw_bytes));
    let file_count = assets.len();
    assets.truncate(top_n);

    Ok(BundleReport {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        build_dir: build_dir.display().to_string(),
        file_count,
        js_raw_bytes: js_raw,
        js_gzip_bytes: js_gz,
        css_raw_bytes: css_raw,
        css_gzip_bytes: css_gz,
        html_raw_bytes: html_raw,
        html_gzip_bytes: html_gz,
        other_raw_bytes: other_raw,
        other_gzip_bytes: other_gz,
        total_raw_bytes: js_raw + css_raw + html_raw + other_raw,
        total_gzip_bytes: js_gz + css_gz + html_gz + other_gz,
        largest_assets: assets,
    })
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir).with_context(|| format!("Failed to read {}", dir.display()))? {
        let path = entry?.path();
        if path.is_dir() {
            collect_files(&path, out)?;
        } else if path.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

fn classify(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("js" | "mjs" | "cjs") => "js",
        Some("css") => "css",
        Some("html" | "htm") => "html",
        _ => "other",
    }
}

fn gzip_size(bytes: &[u8]) -> Result<u64> {
    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(bytes)
        .context("Failed to gzip frontend asset")?;
    let out = enc.finish().context("Failed to finish gzip stream")?;
    Ok(out.len() as u64)
}
