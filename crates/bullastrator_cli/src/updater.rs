use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use flate2::read::GzDecoder;
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tar::Archive;

use crate::cli::UpdateOptions;

pub const DEFAULT_MANIFEST_URL: &str =
    "https://github.com/AthithianV/bullastrator/releases/latest/download/cli-latest.json";
const MANIFEST_URL_ENV: &str = "BULLASTRATOR_RELEASE_MANIFEST_URL";

pub const DEFAULT_PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEY1MTFBM0FBMDdEMTcwMDkKUldRSmNORUhxcU1SOVNveFBlODJJUkQzZ1kvdmlaUlR4QnNXZDk3ci9wYWhDZjA4d3lNTFh6aDUK";
const PUBLIC_KEY_ENV: &str = "BULLASTRATOR_UPDATE_PUBKEY";

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct ReleaseManifest {
    pub version: String,
    pub assets: BTreeMap<String, ReleaseAsset>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct ReleaseAsset {
    pub url: String,
    pub sha256: String,
    pub signature: String,
}

pub async fn run_update(opts: UpdateOptions) -> Result<()> {
    let current_raw = env!("CARGO_PKG_VERSION");
    let manifest_url = resolve_manifest_url(opts.manifest_url.as_deref());

    println!("Checking for updates ({manifest_url})...");
    let client = reqwest::Client::builder()
        .user_agent(format!("bullastrator-cli/{current_raw}"))
        .timeout(Duration::from_secs(60))
        .build()?;

    let manifest: ReleaseManifest = client
        .get(&manifest_url)
        .send()
        .await
        .with_context(|| format!("Failed to fetch release manifest from {manifest_url}"))?
        .error_for_status()
        .with_context(|| format!("Release manifest request failed for {manifest_url}"))?
        .json()
        .await
        .context("Invalid release manifest JSON")?;

    let update_available = is_update_available(current_raw, &manifest.version)?;
    let latest_clean = parse_version(&manifest.version)?.to_string();

    if opts.check {
        println!("Current version: {current_raw}");
        println!("Latest version:  {latest_clean}");
        if update_available {
            println!("Update available. Run `bullastrator update` to install.");
        } else {
            println!("bullastrator is up to date.");
        }
        return Ok(());
    }

    if !update_available && !opts.force {
        println!("bullastrator {current_raw} is already up to date (latest: {latest_clean}).");
        return Ok(());
    }

    let candidates = target_candidates_for(std::env::consts::OS, std::env::consts::ARCH)?;
    let (target, asset) = select_asset(&manifest, candidates)?;
    println!("Downloading bullastrator {latest_clean} for {target}...");

    let archive_bytes = client
        .get(&asset.url)
        .send()
        .await
        .with_context(|| format!("Failed to download release asset from {}", asset.url))?
        .error_for_status()
        .with_context(|| format!("Download failed for {}", asset.url))?
        .bytes()
        .await
        .context("Failed reading downloaded archive")?;

    verify_sha256(&archive_bytes, &asset.sha256)?;
    let public_key = resolve_public_key(opts.pubkey.as_deref());
    verify_minisign_signature(&archive_bytes, &asset.signature, &public_key)?;

    let binary_name = if cfg!(windows) {
        "bullastrator.exe"
    } else {
        "bullastrator"
    };
    let binary_bytes = extract_binary_from_tar_gz(&archive_bytes, binary_name)?;

    let current_exe =
        std::env::current_exe().context("Could not locate the current bullastrator executable")?;
    replace_executable(&current_exe, &binary_bytes)?;

    println!(
        "Updated bullastrator from {current_raw} to {latest_clean} at {}.",
        current_exe.display()
    );
    println!(
        "If bullastrator is currently running (e.g. via systemd), restart the service to apply the update."
    );

    Ok(())
}

pub fn resolve_manifest_url(explicit: Option<&str>) -> String {
    if let Some(url) = explicit {
        let trimmed = url.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    if let Ok(env_url) = std::env::var(MANIFEST_URL_ENV) {
        let trimmed = env_url.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    DEFAULT_MANIFEST_URL.to_string()
}

pub fn resolve_public_key(explicit: Option<&str>) -> String {
    if let Some(key) = explicit {
        let trimmed = key.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    if let Ok(env_key) = std::env::var(PUBLIC_KEY_ENV) {
        let trimmed = env_key.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }

    DEFAULT_PUBLIC_KEY.to_string()
}

pub fn parse_version(raw: &str) -> Result<Version> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    Version::parse(trimmed).with_context(|| format!("Invalid semantic version '{raw}'"))
}

pub fn is_update_available(current: &str, latest: &str) -> Result<bool> {
    let current_ver = parse_version(current)?;
    let latest_ver = parse_version(latest)?;
    Ok(latest_ver > current_ver)
}

pub fn target_candidates_for(os: &str, arch: &str) -> Result<&'static [&'static str]> {
    match (os, arch) {
        ("linux", "x86_64") => Ok(&["x86_64-unknown-linux-gnu", "x86_64-unknown-linux-musl"]),
        ("linux", "aarch64") => Ok(&["aarch64-unknown-linux-gnu", "aarch64-unknown-linux-musl"]),
        ("macos", "aarch64") => Ok(&["aarch64-apple-darwin"]),
        ("macos", "x86_64") => Ok(&["x86_64-apple-darwin"]),
        ("windows", "x86_64") => Ok(&["x86_64-pc-windows-msvc"]),
        _ => bail!("Self-update is not supported on {os}/{arch}"),
    }
}

pub fn select_asset<'a>(
    manifest: &'a ReleaseManifest,
    candidates: &[&str],
) -> Result<(&'a str, &'a ReleaseAsset)> {
    for candidate in candidates {
        if let Some((key, asset)) = manifest.assets.get_key_value(*candidate) {
            return Ok((key.as_str(), asset));
        }
    }

    bail!(
        "Release {} has no binary matching target(s): {}",
        manifest.version,
        candidates.join(", ")
    );
}

pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> Result<()> {
    let expected = expected_hex.trim().to_ascii_lowercase();
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        bail!("Invalid SHA-256 checksum in manifest: '{expected_hex}'");
    }

    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let actual = hex::encode(hasher.finalize());
    if actual != expected {
        bail!("Checksum mismatch: expected {expected}, got {actual}");
    }

    Ok(())
}

pub fn verify_minisign_signature(
    bytes: &[u8],
    signature_str: &str,
    public_key_str: &str,
) -> Result<()> {
    let pubkey_text = decode_minisign_text(public_key_str, "Minisign public key")?;
    let public_key = PublicKey::decode(&pubkey_text)
        .map_err(|error| anyhow::anyhow!("Invalid Minisign public key: {error}"))?;

    let signature_text = decode_minisign_text(signature_str, "Minisign signature")?;
    let signature = Signature::decode(&signature_text)
        .map_err(|error| anyhow::anyhow!("Invalid Minisign signature: {error}"))?;

    public_key
        .verify(bytes, &signature, true)
        .map_err(|error| anyhow::anyhow!("Minisign signature verification failed: {error}"))?;

    Ok(())
}

fn decode_minisign_text(raw: &str, label: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("{label} cannot be empty");
    }

    if trimmed.starts_with("untrusted comment:") {
        return Ok(trimmed.to_string());
    }

    let decoded = STANDARD
        .decode(trimmed)
        .with_context(|| format!("Invalid base64 encoding in {label}"))?;
    String::from_utf8(decoded).with_context(|| format!("{label} is not valid UTF-8"))
}

pub fn extract_binary_from_tar_gz(archive_bytes: &[u8], binary_name: &str) -> Result<Vec<u8>> {
    let gz = GzDecoder::new(archive_bytes);
    let mut archive = Archive::new(gz);
    let entries = archive
        .entries()
        .context("Failed to read tar entries from downloaded archive")?;

    for entry in entries {
        let mut entry = entry.context("Corrupt tar entry in downloaded archive")?;
        if !entry.header().entry_type().is_file() {
            continue;
        }
        let path = entry
            .path()
            .context("Invalid file path in downloaded archive")?;
        let matches = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name == binary_name);
        if matches {
            let mut out = Vec::new();
            entry
                .read_to_end(&mut out)
                .with_context(|| format!("Failed to extract {binary_name} from archive"))?;
            return Ok(out);
        }
    }

    bail!("Archive does not contain binary '{binary_name}'")
}

pub fn replace_executable(current_exe: &Path, new_binary: &[u8]) -> Result<()> {
    let parent = current_exe
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let staged_path = temp_staged_path(parent);

    let write_result = (|| -> Result<()> {
        #[cfg(unix)]
        let mut file = {
            use std::os::unix::fs::OpenOptionsExt;
            fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o755)
                .open(&staged_path)
                .map_err(|error| wrap_permission_err(error, &staged_path))?
        };

        #[cfg(not(unix))]
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&staged_path)
            .map_err(|error| wrap_permission_err(error, &staged_path))?;

        file.write_all(new_binary)?;
        file.sync_all()?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&staged_path, fs::Permissions::from_mode(0o755))?;
        }

        #[cfg(windows)]
        {
            let backup_path = current_exe.with_extension("old.exe");
            let _ = fs::remove_file(&backup_path);
            if current_exe.exists() {
                fs::rename(current_exe, &backup_path)?;
            }
        }

        fs::rename(&staged_path, current_exe)
            .map_err(|error| wrap_permission_err(error, current_exe))?;
        Ok(())
    })();

    if write_result.is_err() {
        let _ = fs::remove_file(&staged_path);
    }

    write_result
}

fn temp_staged_path(dir: &Path) -> PathBuf {
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    dir.join(format!(".bullastrator.update.{pid}.{nanos}.tmp"))
}

fn wrap_permission_err(error: std::io::Error, path: &Path) -> anyhow::Error {
    if error.kind() == std::io::ErrorKind::PermissionDenied {
        anyhow::anyhow!(
            "Permission denied accessing {} ({error}). Try re-running with `sudo bullastrator update`.",
            path.display()
        )
    } else {
        anyhow::Error::new(error).context(format!("Failed updating {}", path.display()))
    }
}
