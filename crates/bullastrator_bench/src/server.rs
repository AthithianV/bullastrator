use std::{
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};

use crate::net::http;

pub fn resolve_release_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|crates_dir| crates_dir.join("target").join("release"))
        .unwrap_or_else(|| PathBuf::from("crates/target/release"))
}

pub fn resolve_default_build_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|crates_dir| crates_dir.parent())
        .map(|repo_root| repo_root.join("build"))
        .unwrap_or_else(|| PathBuf::from("build"))
}

pub fn resolve_selfhosted_binary(
    override_path: Option<&Path>,
    release_dir: &Path,
) -> Result<PathBuf> {
    let default_bin = release_dir.join(exe_name("bullastrator"));
    match override_path {
        Some(p) => p
            .canonicalize()
            .with_context(|| format!("Binary not found: {}", p.display())),
        None => {
            if !default_bin.exists() {
                bail!("Self-hosted binary not found: {}", default_bin.display());
            }
            Ok(default_bin)
        }
    }
}

pub fn exe_name(base: &str) -> String {
    if cfg!(windows) {
        format!("{base}.exe")
    } else {
        base.to_string()
    }
}

pub fn pick_free_port() -> Result<u16> {
    let listener = TcpListener::bind("127.0.0.1:0").context("Failed to bind ephemeral port")?;
    Ok(listener.local_addr()?.port())
}

pub fn get_binary_version(binary: &Path) -> String {
    Command::new(binary)
        .arg("--version")
        .output()
        .ok()
        .and_then(|out| {
            let text = if out.stdout.is_empty() {
                out.stderr
            } else {
                out.stdout
            };
            String::from_utf8(text).ok()
        })
        .and_then(|s| s.lines().next().map(str::to_string))
        .unwrap_or_else(|| "unknown".to_string())
}

pub fn supports_foreground_flag(binary: &Path) -> bool {
    let Ok(out) = Command::new(binary).args(["start", "--help"]).output() else {
        return false;
    };
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    stdout.contains("--foreground") || stderr.contains("--foreground")
}

pub async fn start_selfhosted(
    binary: &Path,
    workdir: &Path,
    port: u16,
    rust_log: &str,
    use_foreground: bool,
) -> Result<(Child, f64)> {
    let mut cmd = Command::new(binary);
    cmd.arg("start");
    if use_foreground {
        cmd.arg("-f");
    }
    cmd.arg("-y")
        .arg("-c")
        .arg(workdir.join("config.json"))
        .arg("--bind")
        .arg("127.0.0.1")
        .arg("--port")
        .arg(port.to_string())
        .arg("--db-path")
        .arg(workdir.join("bench.db"))
        .arg("--key-file")
        .arg(workdir.join("bench.key"))
        .env("RUST_LOG", rust_log)
        .stdout(Stdio::null())
        .stderr(Stdio::piped());

    let t0 = Instant::now();
    let mut child = cmd
        .spawn()
        .with_context(|| format!("Failed to spawn {}", binary.display()))?;

    let ready = http::wait_for_health(port, Duration::from_secs(15)).await;
    if let Err(err) = ready {
        stop_process(&mut child);
        return Err(err);
    }

    if let Ok(Some(status)) = child.try_wait() {
        bail!("Server exited prematurely with status {status}");
    }

    Ok((child, t0.elapsed().as_secs_f64() * 1000.0))
}

pub fn stop_process(child: &mut Child) {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return;
    }

    #[cfg(target_os = "linux")]
    {
        // SAFETY: sending SIGTERM to our own spawned child PID.
        let _ = unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGTERM) };
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if matches!(child.try_wait(), Ok(Some(_))) {
                return;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    let _ = child.kill();
    let _ = child.wait();
}
