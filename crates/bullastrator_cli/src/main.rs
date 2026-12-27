use std::net::SocketAddr;

use anyhow::{Result, bail};
use bullastrator_cli::{
    cli::{
        Command, ConfigOptions, InitOptions, LogsOptions, ServiceOptions, StartOptions,
        parse_env_or_exit, print_help,
    },
    config::{Config, apply_overrides, load_config, resolve_config_path, save_config},
    onboarding::run_onboarding,
    service::{
        PidFileGuard, log_path_for, pid_path_for, read_running_pid, show_logs,
        spawn_background_service, stop_service,
    },
    updater::run_update,
};
use bullastrator_core::{
    state::{AppState, ServerSettings},
    utils::keychain::{KeySource, initialize_encryption_key_from_file},
};
use bullastrator_web::{
    frontend::has_embedded_frontend,
    server::{WebServerConfig, serve_with_shutdown},
};

#[tokio::main]
async fn main() -> Result<()> {
    init_tracing();

    match parse_env_or_exit() {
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
        Command::Stop(opts) => handle_stop(opts),
        Command::Restart(opts) => handle_restart(opts).await,
        Command::Status(opts) => handle_status(opts),
        Command::Logs(opts) => handle_logs(opts).await,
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
    let pid_path = pid_path_for(&config_path);

    if let Some(pid) = read_running_pid(&pid_path)? {
        bail!(
            "Bullastrator is already running (PID {pid}). Run `bullastrator status`, `bullastrator stop`, or `bullastrator restart`."
        );
    }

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

    let address = SocketAddr::new(config.bind_address, config.port);

    if !opts.foreground {
        let pid = spawn_background_service(&config_path, &opts.overrides, address)?;
        let log_path = log_path_for(&config_path);
        println!("Bullastrator started in background (PID {pid})");
        println!("  URL:      http://{address}");
        println!("  Config:   {}", config_path.display());
        println!("  Logs:     {}", log_path.display());
        println!("  PID file: {}", pid_path.display());
        return Ok(());
    }

    let _pid_guard = PidFileGuard::acquire(pid_path)?;
    let pool = bullastrator_storage::initialize_database_at(&config.database_path).await?;
    let settings = ServerSettings {
        theme_color: config.theme_color.clone(),
        vpn_restricted: config.vpn_restricted,
    };
    let state = AppState::new_with_settings(pool, settings).await?;

    println!("Bullastrator listening on http://{address}");
    println!("  Database:         {}", config.database_path.display());
    println!("  VPN restricted:   {}", config.vpn_restricted);
    println!("  Frontend bundled: {}", has_embedded_frontend());

    // The session cookie is always Secure. Browsers still store it for localhost and
    // 127.0.0.1, but on any other host they drop it unless the page came over HTTPS, and
    // sign-in then fails with no visible reason. Say so up front.
    if !config.bind_address.is_loopback() {
        println!();
        println!(
            "  WARNING: the session cookie is marked Secure, so sign-in only works over \
             HTTPS or via localhost."
        );
        println!(
            "           This instance is bound to a non-loopback address — put it behind \
             an HTTPS proxy."
        );
    }

    let web_config = WebServerConfig {
        serve_frontend: true,
        ..Default::default()
    };

    serve_with_shutdown(state, address, web_config, shutdown_signal()).await
}

fn handle_stop(opts: ServiceOptions) -> Result<()> {
    let config_path = resolve_config_path(opts.config_path.as_deref());
    let pid_path = pid_path_for(&config_path);

    match stop_service(&pid_path)? {
        Some(pid) => println!("Stopped Bullastrator (PID {pid})."),
        None => println!("Bullastrator is not running."),
    }
    Ok(())
}

async fn handle_restart(opts: StartOptions) -> Result<()> {
    let config_path = resolve_config_path(opts.config_path.as_deref());
    let pid_path = pid_path_for(&config_path);

    if let Some(pid) = stop_service(&pid_path)? {
        println!("Stopped Bullastrator (PID {pid}).");
    }

    handle_start(opts).await
}

fn handle_status(opts: ServiceOptions) -> Result<()> {
    let config_path = resolve_config_path(opts.config_path.as_deref());
    let pid_path = pid_path_for(&config_path);
    let log_path = log_path_for(&config_path);

    match read_running_pid(&pid_path)? {
        Some(pid) => {
            println!("Status:   running (PID {pid})");
            if config_path.exists() {
                if let Ok(config) = load_config(&config_path) {
                    println!("URL:      http://{}:{}", config.bind_address, config.port);
                }
            }
            println!("Config:   {}", config_path.display());
            println!("Logs:     {}", log_path.display());
            println!("PID file: {}", pid_path.display());
        }
        None => {
            println!("Status: stopped");
            println!("Config: {}", config_path.display());
            println!("Logs:   {}", log_path.display());
        }
    }
    Ok(())
}

async fn handle_logs(opts: LogsOptions) -> Result<()> {
    let config_path = resolve_config_path(opts.config_path.as_deref());
    let log_path = log_path_for(&config_path);
    show_logs(&log_path, opts.lines, opts.follow).await
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sigterm) => {
                sigterm.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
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
    let filter = match tracing_subscriber::EnvFilter::try_from_default_env() {
        Ok(filter) => filter,
        Err(_) if cfg!(debug_assertions) => tracing_subscriber::EnvFilter::new(
            "bullastrator_core=info,bullastrator_web=info,bullastrator_cli=info",
        ),
        Err(_) => return,
    };
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .with_thread_ids(true)
        .init();
}
