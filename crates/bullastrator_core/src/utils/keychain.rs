use std::{fs, io::Write, path::Path, sync::OnceLock};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use keyring::Entry;
use rand::RngCore;

const ENCRYPTION_KEY_ENV: &str = "BULLASTRATOR_ENCRYPTION_KEY";
const KEYCHAIN_SERVICE: &str = "com.bullastrator.desktop";
const KEYCHAIN_ACCOUNT: &str = "connection-encryption-key";
static ENCRYPTION_KEY: OnceLock<String> = OnceLock::new();

pub fn initialize_encryption_key() -> Result<(), String> {
    encryption_key().map(|_| ())
}

/// Initializes the encryption key using `BULLASTRATOR_ENCRYPTION_KEY` if set,
/// or a persistent key file on disk (creating one with 0600 permissions if
/// missing). Intended for headless CLI / VM deployments where an OS desktop
/// keychain is unavailable or non-persistent across reboots.
pub fn initialize_encryption_key_from_file(path: &Path) -> Result<KeySource, String> {
    if ENCRYPTION_KEY.get().is_some() {
        return Ok(KeySource::Cached);
    }

    if let Ok(key) = std::env::var(ENCRYPTION_KEY_ENV) {
        let key = validate_key(&key)?;
        cache_key(key)?;
        return Ok(KeySource::Environment);
    }

    if path.exists() {
        let raw = fs::read_to_string(path).map_err(|error| {
            format!(
                "Failed to read encryption key file {}: {error}",
                path.display()
            )
        })?;
        let key = validate_key(&raw)?;
        cache_key(key)?;
        return Ok(KeySource::ExistingFile);
    }

    let key = generate_encoded_key();
    write_key_file(path, &key)?;
    cache_key(key)?;
    Ok(KeySource::CreatedFile)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    Cached,
    Environment,
    ExistingFile,
    CreatedFile,
}

pub fn encryption_key() -> Result<String, String> {
    if let Some(key) = ENCRYPTION_KEY.get() {
        return Ok(key.clone());
    }

    if let Ok(key) = std::env::var(ENCRYPTION_KEY_ENV) {
        let key = validate_key(&key)?;
        return cache_key(key);
    }

    let entry = Entry::new(KEYCHAIN_SERVICE, KEYCHAIN_ACCOUNT)
        .map_err(|error| format!("Failed to access OS keychain: {error}"))?;
    let key = match entry.get_password() {
        Ok(key) => validate_key(&key)?,
        Err(keyring::Error::NoEntry) => {
            let key = generate_encoded_key();
            entry.set_password(&key).map_err(|error| {
                format!("Failed to store encryption key in OS keychain: {error}")
            })?;
            key
        }
        Err(error) => {
            return Err(format!(
                "Failed to read encryption key from OS keychain: {error}"
            ));
        }
    };

    cache_key(key)
}

pub fn generate_encoded_key() -> String {
    let mut bytes = [0_u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    STANDARD.encode(bytes)
}

pub fn validate_key(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Encryption key cannot be empty".to_string());
    }
    let decoded = STANDARD
        .decode(trimmed)
        .map_err(|error| format!("Encryption key must be valid base64: {error}"))?;
    if decoded.len() != 32 {
        return Err(format!(
            "Encryption key must decode to exactly 32 bytes (got {})",
            decoded.len()
        ));
    }
    Ok(trimmed.to_string())
}

pub fn write_key_file(path: &Path, key: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|error| {
                format!(
                    "Failed to create directory for encryption key {}: {error}",
                    parent.display()
                )
            })?;
        }
    }

    #[cfg(unix)]
    let mut file = {
        use std::os::unix::fs::OpenOptionsExt;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .map_err(|error| {
                format!(
                    "Failed to create encryption key file {}: {error}",
                    path.display()
                )
            })?
    };

    #[cfg(not(unix))]
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| {
            format!(
                "Failed to create encryption key file {}: {error}",
                path.display()
            )
        })?;

    writeln!(file, "{key}").map_err(|error| {
        format!(
            "Failed to write encryption key file {}: {error}",
            path.display()
        )
    })?;

    Ok(())
}

fn cache_key(key: String) -> Result<String, String> {
    match ENCRYPTION_KEY.set(key.clone()) {
        Ok(()) => Ok(key),
        Err(_) => ENCRYPTION_KEY
            .get()
            .cloned()
            .ok_or_else(|| "Encryption key was initialized concurrently".to_string()),
    }
}
