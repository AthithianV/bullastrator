use std::{net::IpAddr, path::PathBuf};

use anyhow::{Context, Result, bail};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Start(StartOptions),
    Init(InitOptions),
    Config(ConfigOptions),
    Update(UpdateOptions),
    Help,
    Version,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupOverrides {
    pub port: Option<u16>,
    pub bind_address: Option<IpAddr>,
    pub database_path: Option<PathBuf>,
    pub encryption_key_path: Option<PathBuf>,
    pub theme_color: Option<String>,
    pub vpn_restricted: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StartOptions {
    pub config_path: Option<PathBuf>,
    pub reconfigure: bool,
    pub non_interactive: bool,
    pub overrides: SetupOverrides,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InitOptions {
    pub config_path: Option<PathBuf>,
    pub non_interactive: bool,
    pub overrides: SetupOverrides,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigOptions {
    pub config_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpdateOptions {
    pub check: bool,
    pub force: bool,
    pub manifest_url: Option<String>,
    pub pubkey: Option<String>,
}

pub fn parse_args<I>(args: I) -> Result<Command>
where
    I: IntoIterator<Item = String>,
{
    let args: Vec<String> = args.into_iter().collect();
    if args.is_empty() {
        return Ok(Command::Help);
    }

    match args[0].as_str() {
        "-h" | "--help" | "help" => Ok(Command::Help),
        "-V" | "--version" | "version" => Ok(Command::Version),
        "start" => parse_start(&args[1..]),
        "init" | "configure" => parse_init(&args[1..]),
        "config" => parse_config(&args[1..]),
        "update" => parse_update(&args[1..]),
        other => bail!("Unknown command or flag '{other}'. Run `bullastrator --help` for usage."),
    }
}

fn parse_start(args: &[String]) -> Result<Command> {
    let mut opts = StartOptions::default();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--reconfigure" => opts.reconfigure = true,
            "-y" | "--non-interactive" => opts.non_interactive = true,
            _ if arg == "--config" || arg == "-c" => {
                opts.config_path = Some(PathBuf::from(next_value(args, &mut i, arg)?));
            }
            _ if arg.starts_with("--config=") => {
                opts.config_path = Some(PathBuf::from(split_eq(arg)));
            }
            _ => {
                if !parse_override_arg(args, &mut i, &mut opts.overrides)? {
                    bail!("Unknown option '{arg}' for `start`. Run `bullastrator --help`.");
                }
            }
        }
        i += 1;
    }
    Ok(Command::Start(opts))
}

fn parse_init(args: &[String]) -> Result<Command> {
    let mut opts = InitOptions::default();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "-y" | "--non-interactive" => opts.non_interactive = true,
            _ if arg == "--config" || arg == "-c" => {
                opts.config_path = Some(PathBuf::from(next_value(args, &mut i, arg)?));
            }
            _ if arg.starts_with("--config=") => {
                opts.config_path = Some(PathBuf::from(split_eq(arg)));
            }
            _ => {
                if !parse_override_arg(args, &mut i, &mut opts.overrides)? {
                    bail!("Unknown option '{arg}' for `init`. Run `bullastrator --help`.");
                }
            }
        }
        i += 1;
    }
    Ok(Command::Init(opts))
}

fn parse_config(args: &[String]) -> Result<Command> {
    let mut opts = ConfigOptions::default();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "-c" | "--config" => {
                opts.config_path = Some(PathBuf::from(next_value(args, &mut i, arg)?));
            }
            _ if arg.starts_with("--config=") => {
                opts.config_path = Some(PathBuf::from(split_eq(arg)));
            }
            _ => bail!("Unknown option '{arg}' for `config`. Run `bullastrator --help`."),
        }
        i += 1;
    }
    Ok(Command::Config(opts))
}

fn parse_update(args: &[String]) -> Result<Command> {
    let mut opts = UpdateOptions::default();
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        match arg.as_str() {
            "-h" | "--help" => return Ok(Command::Help),
            "--check" => opts.check = true,
            "--force" => opts.force = true,
            "--manifest-url" => {
                opts.manifest_url = Some(next_value(args, &mut i, arg)?.to_string());
            }
            _ if arg.starts_with("--manifest-url=") => {
                opts.manifest_url = Some(split_eq(arg).to_string());
            }
            "--pubkey" => {
                opts.pubkey = Some(next_value(args, &mut i, arg)?.to_string());
            }
            _ if arg.starts_with("--pubkey=") => {
                opts.pubkey = Some(split_eq(arg).to_string());
            }
            _ => bail!("Unknown option '{arg}' for `update`. Run `bullastrator --help`."),
        }
        i += 1;
    }
    Ok(Command::Update(opts))
}

fn parse_override_arg(
    args: &[String],
    index: &mut usize,
    overrides: &mut SetupOverrides,
) -> Result<bool> {
    let arg = &args[*index];
    if let Some((flag, value)) = arg.split_once('=') {
        return apply_override_kv(flag, value, overrides);
    }

    match arg.as_str() {
        "--port" | "--bind" | "--db-path" | "--key-file" | "--theme-color" => {
            let value = next_value(args, index, arg)?;
            apply_override_kv(arg, value, overrides)
        }
        "--vpn-restricted" => {
            overrides.vpn_restricted = Some(true);
            Ok(true)
        }
        "--no-vpn-restricted" => {
            overrides.vpn_restricted = Some(false);
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn apply_override_kv(flag: &str, value: &str, overrides: &mut SetupOverrides) -> Result<bool> {
    match flag {
        "--port" => {
            let port = value
                .parse::<u16>()
                .with_context(|| format!("Invalid port '{value}'"))?;
            if port == 0 {
                bail!("Port must be between 1 and 65535");
            }
            overrides.port = Some(port);
            Ok(true)
        }
        "--bind" => {
            let ip = value
                .parse::<IpAddr>()
                .with_context(|| format!("Invalid bind IP '{value}'"))?;
            overrides.bind_address = Some(ip);
            Ok(true)
        }
        "--db-path" => {
            overrides.database_path = Some(PathBuf::from(value));
            Ok(true)
        }
        "--key-file" => {
            overrides.encryption_key_path = Some(PathBuf::from(value));
            Ok(true)
        }
        "--theme-color" => {
            overrides.theme_color = Some(value.to_string());
            Ok(true)
        }
        "--vpn-restricted" => {
            overrides.vpn_restricted = Some(parse_bool(value, flag)?);
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn parse_bool(value: &str, flag: &str) -> Result<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "1" | "yes" | "y" => Ok(true),
        "false" | "0" | "no" | "n" => Ok(false),
        _ => bail!("Invalid boolean '{value}' for {flag}"),
    }
}

fn next_value<'a>(args: &'a [String], index: &mut usize, flag: &str) -> Result<&'a str> {
    *index += 1;
    args.get(*index)
        .map(String::as_str)
        .with_context(|| format!("Missing value after {flag}"))
}

fn split_eq(arg: &str) -> &str {
    arg.split_once('=').map(|(_, v)| v).unwrap_or("")
}

pub fn print_help() {
    println!(
        "\
bullastrator {}

Deploy and run the Bullastrator web application and API server.

USAGE:
    bullastrator <COMMAND> [OPTIONS]

COMMANDS:
    start       Start the Bullastrator web + API server (prompts on first run)
    init        Run interactive setup and write the config & encryption key files
    config      Show the resolved config path, key file status, and saved settings
    update      Download and install the latest bullastrator release binary
    help        Show this help message

OPTIONS (for start / init):
    -c, --config <PATH>            Path to config.json (or BULLASTRATOR_CONFIG)
        --reconfigure              Re-run setup prompts before starting (start only)
    -y, --non-interactive          Accept defaults/flags without prompting
        --bind <IP>                Bind IP address (default: 127.0.0.1)
        --port <PORT>              Server port (default: 3000)
        --db-path <PATH>           SQLite database file path
        --key-file <PATH>          Persistent AES-256 key file path
        --theme-color <HEX>        UI primary theme color (default: #00CADB)
        --vpn-restricted           Restrict access to loopback/private/VPN IPs
    -h, --help                     Print help information
    -V, --version                  Print version information

OPTIONS (for update):
        --check                    Only check whether a newer release is available
        --force                    Reinstall even if already on the latest version
        --manifest-url <URL>       Override cli-latest.json URL (or BULLASTRATOR_RELEASE_MANIFEST_URL)
        --pubkey <KEY>             Override Minisign public key (or BULLASTRATOR_UPDATE_PUBKEY)
",
        env!("CARGO_PKG_VERSION")
    );
}
