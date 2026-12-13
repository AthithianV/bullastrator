use std::{
    io::{self, Write},
    net::IpAddr,
    path::{Path, PathBuf},
};

use anyhow::Result;

use crate::{
    cli::SetupOverrides,
    config::{Config, THEME_PRESETS, apply_overrides, resolve_theme_color},
};

pub fn run_onboarding(
    config_path: &Path,
    existing: Option<&Config>,
    overrides: &SetupOverrides,
) -> Result<Config> {
    let mut base = existing
        .cloned()
        .unwrap_or_else(|| Config::default_for(config_path));
    apply_overrides(&mut base, overrides)?;

    println!("Welcome to Bullastrator setup. Press Enter to accept a default.\n");

    let bind_address = if let Some(ip) = overrides.bind_address {
        ip
    } else {
        ask_ip(
            "Bind address (e.g. 127.0.0.1 or 0.0.0.0 for remote VM access)",
            base.bind_address,
        )?
    };

    let port = if let Some(port) = overrides.port {
        port
    } else {
        ask_port("App port", base.port)?
    };

    let database_path = if let Some(path) = &overrides.database_path {
        path.clone()
    } else {
        ask_path("SQLite database path", &base.database_path)?
    };

    let encryption_key_path = if let Some(path) = &overrides.encryption_key_path {
        path.clone()
    } else {
        ask_path("Encryption key file path", &base.encryption_key_path)?
    };

    let theme_color = if overrides.theme_color.is_some() {
        base.theme_color.clone()
    } else {
        ask_theme_color(&base.theme_color)?
    };

    let vpn_restricted = if let Some(vpn) = overrides.vpn_restricted {
        vpn
    } else {
        ask_yes_no(
            "Restrict access to VPN/private network",
            base.vpn_restricted,
        )?
    };

    Ok(Config {
        bind_address,
        port,
        database_path,
        encryption_key_path,
        theme_color,
        vpn_restricted,
    })
}

fn ask(label: &str, default: &str) -> Result<String> {
    print!("{label} [{default}]: ");
    io::stdout().flush()?;
    let mut value = String::new();
    io::stdin().read_line(&mut value)?;
    let value = value.trim();
    Ok(if value.is_empty() {
        default.to_string()
    } else {
        value.to_string()
    })
}

fn ask_port(label: &str, default: u16) -> Result<u16> {
    loop {
        let raw = ask(label, &default.to_string())?;
        match raw.parse::<u16>() {
            Ok(port) if port > 0 => return Ok(port),
            _ => println!("Please enter a valid port number between 1 and 65535."),
        }
    }
}

fn ask_ip(label: &str, default: IpAddr) -> Result<IpAddr> {
    loop {
        let raw = ask(label, &default.to_string())?;
        match raw.parse::<IpAddr>() {
            Ok(ip) => return Ok(ip),
            Err(_) => println!("Please enter a valid IPv4 or IPv6 address."),
        }
    }
}

fn ask_path(label: &str, default: &Path) -> Result<PathBuf> {
    let default_str = default.to_string_lossy();
    let raw = ask(label, &default_str)?;
    Ok(PathBuf::from(raw))
}

fn ask_theme_color(default: &str) -> Result<String> {
    println!("Theme color options:");
    for (idx, (label, hex)) in THEME_PRESETS.iter().enumerate() {
        println!("  {}) {:<16} {}", idx + 1, label, hex);
    }

    loop {
        let raw = ask(
            &format!(
                "Choose theme color (1-{}, name, or #hex)",
                THEME_PRESETS.len()
            ),
            default,
        )?;
        match resolve_theme_color(&raw) {
            Ok(color) => return Ok(color),
            Err(error) => println!("{error}"),
        }
    }
}

fn ask_yes_no(label: &str, default: bool) -> Result<bool> {
    let hint = if default { "Y/n" } else { "y/N" };
    loop {
        print!("{label} [{hint}]: ");
        io::stdout().flush()?;
        let mut value = String::new();
        io::stdin().read_line(&mut value)?;
        match value.trim().to_ascii_lowercase().as_str() {
            "" => return Ok(default),
            "y" | "yes" => return Ok(true),
            "n" | "no" => return Ok(false),
            _ => println!("Please answer y or n."),
        }
    }
}
