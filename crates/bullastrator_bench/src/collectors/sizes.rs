use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result};
use flate2::{Compression, GzBuilder};
use tar::Builder;
use tempfile::TempDir;

use crate::models::{BundleSize, SizeMetrics};

pub fn measure_binary_size(binary: &Path, label: &str) -> Result<SizeMetrics> {
    let raw_bytes = fs::metadata(binary)
        .with_context(|| format!("Failed to stat binary {}", binary.display()))?
        .len();

    let arcname = binary
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "binary".to_string());

    let tmp = TempDir::new().context("Failed to create temp dir for size measurement")?;
    let targz_raw_bytes = Some(make_targz_size(binary, &arcname, tmp.path())?);

    let (stripped_bytes, targz_stripped_bytes) = if binary_is_stripped(binary) {
        (Some(raw_bytes), targz_raw_bytes)
    } else {
        match strip_copy(binary, &arcname, tmp.path()) {
            Ok(Some(stripped_path)) => {
                let s_bytes = fs::metadata(&stripped_path)
                    .with_context(|| format!("Failed to stat {}", stripped_path.display()))?
                    .len();
                let s_tgz = make_targz_size(&stripped_path, &arcname, tmp.path())?;
                (Some(s_bytes), Some(s_tgz))
            }
            Ok(None) | Err(_) => (None, None),
        }
    };

    Ok(SizeMetrics {
        label: label.to_string(),
        path: binary.display().to_string(),
        raw_bytes,
        stripped_bytes,
        targz_raw_bytes,
        targz_stripped_bytes,
    })
}

pub fn discover_bundles(release_dir: &Path) -> Vec<BundleSize> {
    let bundle_dir = release_dir.join("bundle");
    if !bundle_dir.is_dir() {
        return Vec::new();
    }

    let patterns: &[(&str, &str, &[&str])] = &[
        ("deb", "deb", &["deb"]),
        ("rpm", "rpm", &["rpm"]),
        ("appimage", "appimage", &["AppImage", "appimage"]),
        ("dmg", "dmg", &["dmg"]),
        ("msi", "msi", &["msi"]),
        ("nsis", "nsis", &["exe"]),
    ];

    let mut found = Vec::new();
    for (kind, subdir, exts) in patterns {
        let dir = bundle_dir.join(subdir);
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };

        let mut paths: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(|ext| {
                            exts.iter().any(|wanted| ext.eq_ignore_ascii_case(wanted))
                        })
            })
            .collect();
        paths.sort();

        for path in paths {
            let Ok(meta) = fs::metadata(&path) else {
                continue;
            };
            let Some(name) = path.file_name().map(|n| n.to_string_lossy().into_owned()) else {
                continue;
            };
            found.push(BundleSize {
                kind: (*kind).to_string(),
                name,
                size_bytes: meta.len(),
            });
        }
    }

    found
}

fn make_targz_size(src: &Path, arcname: &str, tmpdir: &Path) -> Result<u64> {
    let out_path = tmpdir.join(format!("{arcname}-{}.tar.gz", std::process::id()));
    let out_file = File::create(&out_path)
        .with_context(|| format!("Failed to create {}", out_path.display()))?;
    let gz = GzBuilder::new()
        .mtime(0)
        .write(out_file, Compression::default());
    let mut tar = Builder::new(gz);
    tar.append_path_with_name(src, arcname)
        .with_context(|| format!("Failed to add {} to tar.gz", src.display()))?;
    let gz = tar.into_inner().context("Failed to finish tar archive")?;
    let _file = gz.finish().context("Failed to finish gzip stream")?;

    Ok(fs::metadata(&out_path)
        .with_context(|| format!("Failed to stat {}", out_path.display()))?
        .len())
}

fn binary_is_stripped(binary: &Path) -> bool {
    let Ok(output) = Command::new("file").arg(binary).output() else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    text.contains("stripped") && !text.contains("not stripped")
}

fn strip_copy(binary: &Path, arcname: &str, tmpdir: &Path) -> Result<Option<PathBuf>> {
    let stripped_path = tmpdir.join(format!("{arcname}.stripped"));
    fs::copy(binary, &stripped_path)
        .with_context(|| format!("Failed to copy {} to temp dir", binary.display()))?;

    let status = match Command::new("strip").arg(&stripped_path).status() {
        Ok(s) => s,
        Err(_) => return Ok(None),
    };
    if !status.success() {
        return Ok(None);
    }

    Ok(Some(stripped_path))
}
