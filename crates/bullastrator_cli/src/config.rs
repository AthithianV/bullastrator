use std::{
    fs,
    io::Write,
    net::{IpAddr, Ipv4Addr},
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail};
use bullastrator_storage::default_database_path;
use serde::{Deserialize, Serialize};

use crate::cli::SetupOverrides;

pub const DEFAULT_THEME: &str = "#00CADB";
pub const DEFAULT_PORT: u16 = 3000;
const CONFIG_PATH_ENV: &str = "BULLASTRATOR_CONFIG";

pub const THEME_PRESETS: &[(&str, &str)] = &[
    ("Cyan (default)", "#00CADB"),
    ("Blue", "#2196F3"),
    ("Indigo", "#3F51B5"),
    ("Purple", "#9C27B0"),
    ("Teal", "#009688"),
    ("Green", "#4CAF50"),
    ("Red", "#F44336"),
    ("Pink", "#E91E63"),
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Config {
    #[serde(default = "default_bind_address")]
    pub bind_address: IpAddr,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_db_path")]
    pub database_path: PathBuf,
    #[serde(default)]
    pub encryption_key_path: PathBuf,
    #[serde(default = "default_theme_color")]
    pub theme_color: String,
    #[serde(default)]
    pub vpn_restricted: bool,
}

impl Config {
    pub fn default_for(config_path: &Path) -> Self {
        Self {
            bind_address: default_bind_address(),
            port: default_port(),
            database_path: default_db_path(),
            encryption_key_path: default_encryption_key_path_for(config_path),
            theme_color: default_theme_color(),
            vpn_restricted: false,
        }
    }
}

pub fn default_bind_address() -> IpAddr {
    IpAddr::V4(Ipv4Addr::LOCALHOST)
}

pub fn default_port() -> u16 {
    DEFAULT_PORT
}

pub fn default_db_path() -> PathBuf {
    default_database_path(true)
}

pub fn default_theme_color() -> String {
    DEFAULT_THEME.to_string()
}

pub fn resolve_theme_color(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("Theme color cannot be empty");
    }

    if let Ok(index) = trimmed.parse::<usize>() {
        if let Some((_, hex)) = index.checked_sub(1).and_then(|idx| THEME_PRESETS.get(idx)) {
            return Ok((*hex).to_string());
        }
        bail!(
            "Theme preset choice must be between 1 and {}",
            THEME_PRESETS.len()
        );
    }

    let normalized_name = trimmed.to_ascii_lowercase();
    if normalized_name == "default" || normalized_name == "cyan" {
        return Ok(DEFAULT_THEME.to_string());
    }
    for (label, hex) in THEME_PRESETS {
        if label.eq_ignore_ascii_case(trimmed) {
            return Ok((*hex).to_string());
        }
    }

    let hex_body = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if (hex_body.len() == 3 || hex_body.len() == 6)
        && hex_body.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return Ok(format!("#{}", hex_body.to_ascii_uppercase()));
    }

    bail!(
        "Invalid color '{raw}'. Choose a preset (1-{}) or enter a hex color like #00CADB",
        THEME_PRESETS.len()
    )
}

pub fn resolve_config_path(explicit: Option<&Path>) -> PathBuf {
    if let Some(path) = explicit {
        return path.to_path_buf();
    }

    if let Ok(env_path) = std::env::var(CONFIG_PATH_ENV) {
        let trimmed = env_path.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }

    dirs_next::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("bullastrator/config.json")
}

pub fn default_encryption_key_path_for(config_path: &Path) -> PathBuf {
    config_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
        .join("encryption.key")
}

pub fn load_config(path: &Path) -> Result<Config> {
    let saved = fs::read_to_string(path)
        .with_context(|| format!("Could not read config at {}", path.display()))?;
    let mut config: Config = serde_json::from_str(&saved)
        .with_context(|| format!("Invalid config JSON at {}", path.display()))?;
    if config.encryption_key_path.as_os_str().is_empty() {
        config.encryption_key_path = default_encryption_key_path_for(path);
    }
    Ok(config)
}

pub fn save_config(path: &Path, config: &Config) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).with_context(|| {
                format!("Failed to create config directory {}", parent.display())
            })?;
        }
    }

    let bytes = serde_json::to_vec_pretty(config)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .with_context(|| format!("Failed to write {}", path.display()))?;
        file.write_all(&bytes)?;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }

    #[cfg(not(unix))]
    {
        fs::write(path, bytes).with_context(|| format!("Failed to write {}", path.display()))?;
    }

    Ok(())
}

pub fn apply_overrides(config: &mut Config, overrides: &SetupOverrides) -> Result<()> {
    if let Some(bind_address) = overrides.bind_address {
        config.bind_address = bind_address;
    }
    if let Some(port) = overrides.port {
        config.port = port;
    }
    if let Some(database_path) = &overrides.database_path {
        config.database_path = database_path.clone();
    }
    if let Some(encryption_key_path) = &overrides.encryption_key_path {
        config.encryption_key_path = encryption_key_path.clone();
    }
    if let Some(theme_color) = &overrides.theme_color {
        config.theme_color = resolve_theme_color(theme_color)?;
    }
    if let Some(vpn_restricted) = overrides.vpn_restricted {
        config.vpn_restricted = vpn_restricted;
    }
    Ok(())
}
