use std::{net::IpAddr, path::PathBuf};

use anyhow::Result;
use clap::{Args, CommandFactory, Parser, Subcommand, error::ErrorKind};

#[derive(Debug, Parser)]
#[command(
    name = "bullastrator",
    version,
    about = "Deploy and run the Bullastrator web application and API server."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<CliSubcommand>,
}

#[derive(Debug, Subcommand)]
enum CliSubcommand {
    /// Start the Bullastrator web + API server (runs as a background service by default)
    Start(StartArgs),
    /// Stop the running Bullastrator background service
    Stop(StopArgs),
    /// Restart the Bullastrator background service
    Restart(RestartArgs),
    /// Show whether the Bullastrator background service is running
    Status(StatusArgs),
    /// Show logs from the Bullastrator background service
    Logs(LogsArgs),
    /// Run interactive setup and write the config & encryption key files
    #[command(visible_alias = "configure")]
    Init(InitArgs),
    /// Show the resolved config path, key file status, and saved settings
    Config(ConfigArgs),
    /// Download and install the latest bullastrator release binary
    Update(UpdateArgs),
}

#[derive(Debug, Args)]
struct StartArgs {
    /// Path to config.json (or BULLASTRATOR_CONFIG)
    #[arg(short = 'c', long = "config", value_name = "PATH")]
    config_path: Option<PathBuf>,
    /// Re-run setup prompts before starting
    #[arg(long)]
    reconfigure: bool,
    /// Accept defaults/flags without prompting
    #[arg(short = 'y', long = "non-interactive")]
    non_interactive: bool,
    /// Run in the foreground instead of detaching as a background service
    #[arg(short = 'f', long = "foreground")]
    foreground: bool,
    #[command(flatten)]
    overrides: SetupOverrideArgs,
}

#[derive(Debug, Args)]
struct StopArgs {
    /// Path to config.json (or BULLASTRATOR_CONFIG)
    #[arg(short = 'c', long = "config", value_name = "PATH")]
    config_path: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct RestartArgs {
    /// Path to config.json (or BULLASTRATOR_CONFIG)
    #[arg(short = 'c', long = "config", value_name = "PATH")]
    config_path: Option<PathBuf>,
    /// Accept defaults/flags without prompting if config does not exist yet
    #[arg(short = 'y', long = "non-interactive")]
    non_interactive: bool,
    /// Run in the foreground instead of detaching as a background service
    #[arg(short = 'f', long = "foreground")]
    foreground: bool,
    #[command(flatten)]
    overrides: SetupOverrideArgs,
}

#[derive(Debug, Args)]
struct StatusArgs {
    /// Path to config.json (or BULLASTRATOR_CONFIG)
    #[arg(short = 'c', long = "config", value_name = "PATH")]
    config_path: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct LogsArgs {
    /// Path to config.json (or BULLASTRATOR_CONFIG)
    #[arg(short = 'c', long = "config", value_name = "PATH")]
    config_path: Option<PathBuf>,
    /// Number of recent log lines to display
    #[arg(short = 'n', long = "lines", default_value_t = 100, value_name = "N")]
    lines: usize,
    /// Follow log output continuously
    #[arg(short = 'f', long = "follow")]
    follow: bool,
}

#[derive(Debug, Args)]
struct InitArgs {
    /// Path to config.json (or BULLASTRATOR_CONFIG)
    #[arg(short = 'c', long = "config", value_name = "PATH")]
    config_path: Option<PathBuf>,
    /// Accept defaults/flags without prompting
    #[arg(short = 'y', long = "non-interactive")]
    non_interactive: bool,
    #[command(flatten)]
    overrides: SetupOverrideArgs,
}

#[derive(Debug, Args)]
struct ConfigArgs {
    /// Path to config.json (or BULLASTRATOR_CONFIG)
    #[arg(short = 'c', long = "config", value_name = "PATH")]
    config_path: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct UpdateArgs {
    /// Only check whether a newer release is available
    #[arg(long)]
    check: bool,
    /// Reinstall even if already on the latest version
    #[arg(long)]
    force: bool,
    /// Override cli-latest.json URL (or BULLASTRATOR_RELEASE_MANIFEST_URL)
    #[arg(long = "manifest-url", value_name = "URL")]
    manifest_url: Option<String>,
    /// Override Minisign public key (or BULLASTRATOR_UPDATE_PUBKEY)
    #[arg(long, value_name = "KEY")]
    pubkey: Option<String>,
}

#[derive(Debug, Args, Default)]
struct SetupOverrideArgs {
    /// Server port (default: 3000)
    #[arg(long, value_name = "PORT", value_parser = clap::value_parser!(u16).range(1..))]
    port: Option<u16>,
    /// Bind IP address (default: 127.0.0.1)
    #[arg(long = "bind", value_name = "IP")]
    bind_address: Option<IpAddr>,
    /// SQLite database file path
    #[arg(long = "db-path", value_name = "PATH")]
    database_path: Option<PathBuf>,
    /// Persistent AES-256 key file path
    #[arg(long = "key-file", value_name = "PATH")]
    encryption_key_path: Option<PathBuf>,
    /// UI primary theme color: preset (1-8, name) or hex (default: #00CADB)
    #[arg(long = "theme-color", value_name = "COLOR")]
    theme_color: Option<String>,
    /// Restrict access to loopback/private/VPN IPs
    #[arg(
        long = "vpn-restricted",
        num_args = 0..=1,
        default_missing_value = "true",
        require_equals = true,
        conflicts_with = "no_vpn_restricted"
    )]
    vpn_restricted: Option<bool>,
    /// Disable VPN/private network restriction
    #[arg(long = "no-vpn-restricted")]
    no_vpn_restricted: bool,
}

impl From<SetupOverrideArgs> for SetupOverrides {
    fn from(args: SetupOverrideArgs) -> Self {
        Self {
            port: args.port,
            bind_address: args.bind_address,
            database_path: args.database_path,
            encryption_key_path: args.encryption_key_path,
            theme_color: args.theme_color,
            vpn_restricted: if args.no_vpn_restricted {
                Some(false)
            } else {
                args.vpn_restricted
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Start(StartOptions),
    Stop(ServiceOptions),
    Restart(StartOptions),
    Status(ServiceOptions),
    Logs(LogsOptions),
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
    pub foreground: bool,
    pub overrides: SetupOverrides,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServiceOptions {
    pub config_path: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogsOptions {
    pub config_path: Option<PathBuf>,
    pub lines: usize,
    pub follow: bool,
}

impl Default for LogsOptions {
    fn default() -> Self {
        Self {
            config_path: None,
            lines: 100,
            follow: false,
        }
    }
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

pub fn parse_env_or_exit() -> Command {
    let cli = Cli::parse();
    map_subcommand(cli.command)
}

pub fn parse_args<I>(args: I) -> Result<Command>
where
    I: IntoIterator<Item = String>,
{
    let full_args = std::iter::once("bullastrator".to_string()).chain(args);
    match Cli::try_parse_from(full_args) {
        Ok(cli) => Ok(map_subcommand(cli.command)),
        Err(error) => match error.kind() {
            ErrorKind::DisplayHelp => Ok(Command::Help),
            ErrorKind::DisplayVersion => Ok(Command::Version),
            _ => Err(anyhow::Error::new(error)),
        },
    }
}

fn map_subcommand(subcommand: Option<CliSubcommand>) -> Command {
    match subcommand {
        None => Command::Help,
        Some(CliSubcommand::Start(args)) => Command::Start(StartOptions {
            config_path: args.config_path,
            reconfigure: args.reconfigure,
            non_interactive: args.non_interactive,
            foreground: args.foreground,
            overrides: args.overrides.into(),
        }),
        Some(CliSubcommand::Stop(args)) => Command::Stop(ServiceOptions {
            config_path: args.config_path,
        }),
        Some(CliSubcommand::Restart(args)) => Command::Restart(StartOptions {
            config_path: args.config_path,
            reconfigure: false,
            non_interactive: args.non_interactive,
            foreground: args.foreground,
            overrides: args.overrides.into(),
        }),
        Some(CliSubcommand::Status(args)) => Command::Status(ServiceOptions {
            config_path: args.config_path,
        }),
        Some(CliSubcommand::Logs(args)) => Command::Logs(LogsOptions {
            config_path: args.config_path,
            lines: args.lines,
            follow: args.follow,
        }),
        Some(CliSubcommand::Init(args)) => Command::Init(InitOptions {
            config_path: args.config_path,
            non_interactive: args.non_interactive,
            overrides: args.overrides.into(),
        }),
        Some(CliSubcommand::Config(args)) => Command::Config(ConfigOptions {
            config_path: args.config_path,
        }),
        Some(CliSubcommand::Update(args)) => Command::Update(UpdateOptions {
            check: args.check,
            force: args.force,
            manifest_url: args.manifest_url,
            pubkey: args.pubkey,
        }),
    }
}

pub fn print_help() {
    let mut cmd = Cli::command();
    let _ = cmd.print_help();
    println!();
}
