use std::net::SocketAddr;

use anyhow::Result;
use bullastrator_cli::{
    cli::{Command, ConfigOptions, InitOptions, StartOptions, parse_args, print_help},
    config::{Config, apply_overrides, load_config, resolve_config_path, save_config},
    onboarding::run_onboarding,
    updater::run_update,
};
use bullastrator_core::{
    state::{AppState, ServerSettings},
    utils::keychain::{KeySource, initialize_encryption_key_from_file},
};
use bullastrator_web::{
    frontend::has_embedded_frontend,
    server::{WebServerConfig, serve_with_config},
};

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();

    match parse_args(std::env::args().skip(1))? {
        Command::Help => {
            print_help();
            Ok(())
        }
        Command::Version => {
            println!("bullastrator {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Command::Init(opts) => handle_init(opts),
        Command::Config(opts) => handle_config(opts),
        Command::Update(opts) => run_update(opts).await,
        Command::Start(opts) => handle_start(opts).await,
    }
}

fn handle_init(opts: InitOptions) -> Result<()> {
    let config_path = resolve_config_path(opts.config_path.as_deref());
    let existing = if config_path.exists() {
        Some(load_config(&config_path)?)
    } else {
        None
    };

    let config = if opts.non_interactive {
        let mut cfg = existing.unwrap_or_else(|| Config::default_for(&config_path));
        apply_overrides(&mut cfg, &opts.overrides)?;
        cfg
    } else {
        run_onboarding(&config_path, existing.as_ref(), &opts.overrides)?
    };

    save_config(&config_path, &config)?;
    println!("Saved configuration to {}", config_path.display());

    let key_source = initialize_encryption_key_from_file(&config.encryption_key_path)
        .map_err(anyhow::Error::msg)?;
    print_key_status(&config, key_source);

    Ok(())
}

fn handle_config(opts: ConfigOptions) -> Result<()> {
    let config_path = resolve_config_path(opts.config_path.as_deref());
    println!("Config path: {}", config_path.display());
    if !config_path.exists() {
        println!("Status: not initialized yet (run `bullastrator init` or `bullastrator start`)");
        return Ok(());
    }

    let config = load_config(&config_path)?;
    println!(
        "Encryption key file: {} ({})",
        config.encryption_key_path.display(),
        if config.encryption_key_path.exists() {
            "present"
        } else {
            "not created yet"
        }
    );
    println!("Embedded frontend: {}", has_embedded_frontend());
    println!("{}", serde_json::to_string_pretty(&config)?);
    Ok(())
}

async fn handle_start(opts: StartOptions) -> Result<()> {
    let config_path = resolve_config_path(opts.config_path.as_deref());

    let mut config = if config_path.exists() && !opts.reconfigure {
        let loaded = load_config(&config_path)?;
        println!(
            "Using saved Bullastrator configuration: {}",
            config_path.display()
        );
        loaded
    } else if opts.non_interactive {
        let existing = if config_path.exists() {
            Some(load_config(&config_path)?)
        } else {
            None
        };
        let mut cfg = existing.unwrap_or_else(|| Config::default_for(&config_path));
        apply_overrides(&mut cfg, &opts.overrides)?;
        save_config(&config_path, &cfg)?;
        println!("Saved configuration to {}", config_path.display());
        cfg
    } else {
        let existing = if config_path.exists() {
            Some(load_config(&config_path)?)
        } else {
            None
        };
        let cfg = run_onboarding(&config_path, existing.as_ref(), &opts.overrides)?;
        save_config(&config_path, &cfg)?;
        println!("Saved configuration to {}", config_path.display());
        cfg
    };

    // Allow per-run CLI overrides without mutating saved config unless init/--reconfigure was used.
    apply_overrides(&mut config, &opts.overrides)?;

    let key_source = initialize_encryption_key_from_file(&config.encryption_key_path)
        .map_err(anyhow::Error::msg)?;
    print_key_status(&config, key_source);

    let pool = bullastrator_storage::initialize_database_at(&config.database_path).await?;
    let settings = ServerSettings {
        theme_color: config.theme_color.clone(),
        vpn_restricted: config.vpn_restricted,
        ..Default::default()
    };
    let state = AppState::new_with_settings(pool, settings).await?;

    let address = SocketAddr::new(config.bind_address, config.port);

    println!("Bullastrator listening on http://{address}");
    println!("  Database:         {}", config.database_path.display());
    println!("  VPN restricted:   {}", config.vpn_restricted);
    println!("  Frontend bundled: {}", has_embedded_frontend());

    let web_config = WebServerConfig {
        serve_frontend: true,
        ..Default::default()
    };

    serve_with_config(state, address, web_config).await
}

fn print_key_status(config: &Config, source: KeySource) {
    match source {
        KeySource::CreatedFile => {
            println!(
                "Created new encryption key at {} (permissions 0600). Back up this file; losing it makes saved Redis passwords unreadable.",
                config.encryption_key_path.display()
            );
        }
        KeySource::ExistingFile => {
            println!(
                "Loaded encryption key from {}",
                config.encryption_key_path.display()
            );
        }
        KeySource::Environment => {
            println!("Loaded encryption key from BULLASTRATOR_ENCRYPTION_KEY environment variable");
        }
        KeySource::Cached => {}
    }
}

fn init_tracing() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
        tracing_subscriber::EnvFilter::new(
            "bullastrator_core=info,bullastrator_web=info,bullastrator_cli=info",
        )
    });
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_thread_ids(true)
        .init();
}
