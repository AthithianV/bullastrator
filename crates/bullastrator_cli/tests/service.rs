use std::{
    ffi::OsString,
    fs,
    net::{IpAddr, Ipv4Addr, TcpListener},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use bullastrator_cli::{
    cli::SetupOverrides,
    service::{build_foreground_args, log_path_for, pid_path_for, read_running_pid, stop_service},
};

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), nanos));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = stop_service(&self.0.join("bullastrator.pid"));
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn derives_pid_and_log_paths_from_config() {
    let cfg = Path::new("/var/lib/bullastrator/config.json");
    assert_eq!(
        pid_path_for(cfg),
        PathBuf::from("/var/lib/bullastrator/bullastrator.pid")
    );
    assert_eq!(
        log_path_for(cfg),
        PathBuf::from("/var/lib/bullastrator/bullastrator.log")
    );
}

#[test]
fn builds_foreground_args_with_overrides() {
    let cfg = Path::new("/tmp/config.json");
    let overrides = SetupOverrides {
        port: Some(8080),
        bind_address: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        database_path: Some("/tmp/db.sqlite".into()),
        encryption_key_path: Some("/tmp/enc.key".into()),
        theme_color: Some("#00CADB".to_string()),
        vpn_restricted: Some(true),
    };

    let args: Vec<OsString> = build_foreground_args(cfg, &overrides);
    assert_eq!(
        args,
        vec![
            OsString::from("start"),
            OsString::from("--foreground"),
            OsString::from("--non-interactive"),
            OsString::from("--config"),
            OsString::from("/tmp/config.json"),
            OsString::from("--port"),
            OsString::from("8080"),
            OsString::from("--bind"),
            OsString::from("127.0.0.1"),
            OsString::from("--db-path"),
            OsString::from("/tmp/db.sqlite"),
            OsString::from("--key-file"),
            OsString::from("/tmp/enc.key"),
            OsString::from("--theme-color"),
            OsString::from("#00CADB"),
            OsString::from("--vpn-restricted=true"),
        ]
    );
}

#[test]
fn cleans_up_stale_or_invalid_pid_file() {
    let dir = TempDirGuard::new("bullastrator_stale_pid");
    let pid_path = dir.path().join("bullastrator.pid");

    fs::write(&pid_path, "not-a-pid\n").unwrap();
    assert_eq!(read_running_pid(&pid_path).unwrap(), None);
    assert!(!pid_path.exists());

    // Current process is cargo test runner, not bullastrator server binary.
    fs::write(&pid_path, format!("{}\n", std::process::id())).unwrap();
    assert_eq!(read_running_pid(&pid_path).unwrap(), None);
    assert!(!pid_path.exists());
}

#[test]
fn background_service_lifecycle_start_status_logs_restart_stop() {
    let dir = TempDirGuard::new("bullastrator_service_e2e");
    let config_path = dir.path().join("config.json");
    let db_path = dir.path().join("bullastrator.db");
    let key_path = dir.path().join("encryption.key");

    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };

    let bin = env!("CARGO_BIN_EXE_bullastrator");

    // Start in background (returns prompt immediately).
    let start_out = Command::new(bin)
        .args([
            "start",
            "--non-interactive",
            "--config",
            config_path.to_str().unwrap(),
            "--db-path",
            db_path.to_str().unwrap(),
            "--key-file",
            key_path.to_str().unwrap(),
            "--port",
            &port.to_string(),
        ])
        .output()
        .unwrap();
    assert!(
        start_out.status.success(),
        "start failed: stdout={}, stderr={}",
        String::from_utf8_lossy(&start_out.stdout),
        String::from_utf8_lossy(&start_out.stderr)
    );
    let start_stdout = String::from_utf8_lossy(&start_out.stdout);
    assert!(start_stdout.contains("started in background"));

    // Status should report running.
    let status_out = Command::new(bin)
        .args(["status", "--config", config_path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(status_out.status.success());
    let status_stdout = String::from_utf8_lossy(&status_out.stdout);
    assert!(status_stdout.contains("running (PID"));

    // Duplicate start should fail cleanly.
    let dup_out = Command::new(bin)
        .args([
            "start",
            "--non-interactive",
            "--config",
            config_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(!dup_out.status.success());
    assert!(String::from_utf8_lossy(&dup_out.stderr).contains("already running"));

    // Logs should contain startup output.
    let logs_out = Command::new(bin)
        .args(["logs", "--config", config_path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(logs_out.status.success());
    assert!(String::from_utf8_lossy(&logs_out.stdout).contains("Bullastrator listening"));

    // Restart should replace the background process cleanly.
    let restart_out = Command::new(bin)
        .args([
            "restart",
            "--non-interactive",
            "--config",
            config_path.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        restart_out.status.success(),
        "restart failed: stderr={}",
        String::from_utf8_lossy(&restart_out.stderr)
    );
    let restart_stdout = String::from_utf8_lossy(&restart_out.stdout);
    assert!(restart_stdout.contains("Stopped Bullastrator"));
    assert!(restart_stdout.contains("started in background"));

    // Stop should terminate the background process and clean up PID file.
    let stop_out = Command::new(bin)
        .args(["stop", "--config", config_path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(stop_out.status.success());
    assert!(String::from_utf8_lossy(&stop_out.stdout).contains("Stopped Bullastrator"));

    let stopped_status = Command::new(bin)
        .args(["status", "--config", config_path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(stopped_status.status.success());
    assert!(String::from_utf8_lossy(&stopped_status.stdout).contains("stopped"));
}
