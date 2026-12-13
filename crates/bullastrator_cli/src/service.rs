use std::{
    ffi::OsString,
    fs::{self, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream},
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};

use crate::cli::SetupOverrides;

const STARTUP_WAIT_TIMEOUT: Duration = Duration::from_secs(3);
const STOP_TERM_TIMEOUT: Duration = Duration::from_secs(5);
const STOP_KILL_TIMEOUT: Duration = Duration::from_secs(1);
const POLL_INTERVAL: Duration = Duration::from_millis(50);

pub fn service_dir_for(config_path: &Path) -> &Path {
    config_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

pub fn pid_path_for(config_path: &Path) -> PathBuf {
    service_dir_for(config_path).join("bullastrator.pid")
}

pub fn log_path_for(config_path: &Path) -> PathBuf {
    service_dir_for(config_path).join("bullastrator.log")
}

/// Writes the current process PID to `pid_path` and removes it on drop if it still matches.
pub struct PidFileGuard {
    path: PathBuf,
    pid: u32,
}

impl PidFileGuard {
    pub fn acquire(path: PathBuf) -> Result<Self> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }

        let pid = std::process::id();
        fs::write(&path, format!("{pid}\n"))
            .with_context(|| format!("Failed to write PID file at {}", path.display()))?;

        Ok(Self { path, pid })
    }
}

impl Drop for PidFileGuard {
    fn drop(&mut self) {
        remove_pid_if_matches(&self.path, self.pid);
    }
}

pub fn read_running_pid(pid_path: &Path) -> Result<Option<u32>> {
    if !pid_path.exists() {
        return Ok(None);
    }

    let raw = fs::read_to_string(pid_path)
        .with_context(|| format!("Failed to read PID file at {}", pid_path.display()))?;
    let Ok(pid) = raw.trim().parse::<u32>() else {
        let _ = fs::remove_file(pid_path);
        return Ok(None);
    };

    if is_bullastrator_process_alive(pid) {
        Ok(Some(pid))
    } else {
        remove_pid_if_matches(pid_path, pid);
        Ok(None)
    }
}

pub fn spawn_background_service(
    config_path: &Path,
    overrides: &SetupOverrides,
    address: SocketAddr,
) -> Result<u32> {
    let exe =
        std::env::current_exe().context("Could not locate the current bullastrator executable")?;
    let log_path = log_path_for(config_path);
    let pid_path = pid_path_for(config_path);

    if let Some(parent) = log_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    let log_stdout = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .with_context(|| format!("Failed to open log file at {}", log_path.display()))?;
    let log_stderr = log_stdout
        .try_clone()
        .with_context(|| format!("Failed to clone log file handle for {}", log_path.display()))?;

    let mut cmd = Command::new(exe);
    cmd.args(build_foreground_args(config_path, overrides))
        .stdin(Stdio::null())
        .stdout(Stdio::from(log_stdout))
        .stderr(Stdio::from(log_stderr));

    // Detach into its own session so closing the invoking terminal does not send SIGHUP.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }

    let mut child = cmd
        .spawn()
        .context("Failed to start Bullastrator background process")?;
    let child_pid = child.id();

    let probe_addr = probe_socket_addr(address);
    let deadline = Instant::now() + STARTUP_WAIT_TIMEOUT;
    let mut saw_pid_file = false;

    while Instant::now() < deadline {
        if let Some(status) = child.try_wait()? {
            remove_pid_if_matches(&pid_path, child_pid);
            let tail = read_log_tail(&log_path, 20).unwrap_or_default();
            if tail.is_empty() {
                bail!(
                    "Bullastrator background process exited immediately with status {status}. Check logs at {}",
                    log_path.display()
                );
            }
            bail!(
                "Bullastrator background process exited immediately with status {status}. Recent logs ({}):\n{tail}",
                log_path.display()
            );
        }

        if read_pid_value(&pid_path) == Some(child_pid) {
            saw_pid_file = true;
            if TcpStream::connect_timeout(&probe_addr, POLL_INTERVAL).is_ok() {
                return Ok(child_pid);
            }
        }

        std::thread::sleep(POLL_INTERVAL);
    }

    if let Some(status) = child.try_wait()? {
        remove_pid_if_matches(&pid_path, child_pid);
        bail!(
            "Bullastrator background process exited with status {status}. Check logs at {}",
            log_path.display()
        );
    }

    if saw_pid_file || is_bullastrator_process_alive(child_pid) {
        return Ok(child_pid);
    }

    bail!(
        "Bullastrator background process did not stay running. Check logs at {}",
        log_path.display()
    )
}

pub fn stop_service(pid_path: &Path) -> Result<Option<u32>> {
    let Some(pid) = read_running_pid(pid_path)? else {
        return Ok(None);
    };

    send_signal(pid, libc::SIGTERM)?;
    if wait_until_exited(pid, STOP_TERM_TIMEOUT) {
        remove_pid_if_matches(pid_path, pid);
        return Ok(Some(pid));
    }

    eprintln!(
        "Bullastrator (PID {pid}) did not stop within {}s; sending SIGKILL...",
        STOP_TERM_TIMEOUT.as_secs()
    );
    send_signal(pid, libc::SIGKILL)?;
    if wait_until_exited(pid, STOP_KILL_TIMEOUT) {
        remove_pid_if_matches(pid_path, pid);
        return Ok(Some(pid));
    }

    bail!("Failed to stop Bullastrator (PID {pid})")
}

pub async fn show_logs(log_path: &Path, lines: usize, follow: bool) -> Result<()> {
    if !log_path.exists() {
        println!("No log file found at {}.", log_path.display());
        if !follow {
            return Ok(());
        }
        println!("Waiting for log output...");
        while !log_path.exists() {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => return Ok(()),
                _ = tokio::time::sleep(Duration::from_millis(200)) => {}
            }
        }
    }

    let initial = read_log_tail(log_path, lines)?;
    if !initial.is_empty() {
        println!("{initial}");
    }

    if !follow {
        return Ok(());
    }

    let mut offset = fs::metadata(log_path).map(|m| m.len()).unwrap_or(0);
    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => break,
            _ = tokio::time::sleep(Duration::from_millis(200)) => {
                let Ok(meta) = fs::metadata(log_path) else {
                    continue;
                };
                let len = meta.len();
                if len < offset {
                    offset = 0;
                }
                if len > offset {
                    let mut file = fs::File::open(log_path)?;
                    file.seek(SeekFrom::Start(offset))?;
                    let mut buf = Vec::new();
                    file.read_to_end(&mut buf)?;
                    offset += buf.len() as u64;
                    let text = String::from_utf8_lossy(&buf);
                    print!("{text}");
                    io::stdout().flush()?;
                }
            }
        }
    }

    Ok(())
}

pub fn build_foreground_args(config_path: &Path, overrides: &SetupOverrides) -> Vec<OsString> {
    let mut args: Vec<OsString> = vec![
        "start".into(),
        "--foreground".into(),
        "--non-interactive".into(),
        "--config".into(),
        config_path.as_os_str().to_os_string(),
    ];

    if let Some(port) = overrides.port {
        args.push("--port".into());
        args.push(port.to_string().into());
    }
    if let Some(bind_address) = overrides.bind_address {
        args.push("--bind".into());
        args.push(bind_address.to_string().into());
    }
    if let Some(db_path) = &overrides.database_path {
        args.push("--db-path".into());
        args.push(db_path.as_os_str().to_os_string());
    }
    if let Some(key_path) = &overrides.encryption_key_path {
        args.push("--key-file".into());
        args.push(key_path.as_os_str().to_os_string());
    }
    if let Some(theme_color) = &overrides.theme_color {
        args.push("--theme-color".into());
        args.push(theme_color.into());
    }
    if let Some(vpn_restricted) = overrides.vpn_restricted {
        args.push(format!("--vpn-restricted={vpn_restricted}").into());
    }

    args
}

fn probe_socket_addr(address: SocketAddr) -> SocketAddr {
    match address.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => {
            SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), address.port())
        }
        IpAddr::V6(ip) if ip.is_unspecified() => {
            SocketAddr::new(IpAddr::V6(Ipv6Addr::LOCALHOST), address.port())
        }
        _ => address,
    }
}

fn read_pid_value(pid_path: &Path) -> Option<u32> {
    fs::read_to_string(pid_path)
        .ok()
        .and_then(|raw| raw.trim().parse::<u32>().ok())
}

fn remove_pid_if_matches(pid_path: &Path, expected_pid: u32) {
    if read_pid_value(pid_path) == Some(expected_pid) {
        let _ = fs::remove_file(pid_path);
    }
}

fn send_signal(pid: u32, signal: libc::c_int) -> Result<()> {
    let rc = unsafe { libc::kill(pid as libc::pid_t, signal) };
    if rc == 0 {
        return Ok(());
    }

    let err = io::Error::last_os_error();
    if err.raw_os_error() == Some(libc::ESRCH) {
        return Ok(());
    }

    Err(err).with_context(|| format!("Failed to send signal {signal} to PID {pid}"))
}

fn wait_until_exited(pid: u32, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if !is_bullastrator_process_alive(pid) {
            return true;
        }
        std::thread::sleep(POLL_INTERVAL);
    }
    !is_bullastrator_process_alive(pid)
}

fn is_bullastrator_process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }

    let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
    if rc != 0 {
        return io::Error::last_os_error().raw_os_error() == Some(libc::EPERM);
    }

    if let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat")) {
        if let Some(idx) = stat.rfind(')') {
            if let Some(state) = stat[idx + 1..].trim_start().chars().next() {
                if state == 'Z' || state == 'X' {
                    return false;
                }
            }
        }
    }

    if let Ok(cmdline) = fs::read(format!("/proc/{pid}/cmdline")) {
        if let Some(arg0) = cmdline.split(|&b| b == 0).next().filter(|s| !s.is_empty()) {
            let arg0_str = String::from_utf8_lossy(arg0);
            let exe_name = Path::new(arg0_str.as_ref())
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("");
            if exe_name != "bullastrator" && !exe_name.starts_with("bullastrator-") {
                return false;
            }
        }
    }

    true
}

fn read_log_tail(log_path: &Path, line_count: usize) -> Result<String> {
    if line_count == 0 {
        return Ok(String::new());
    }

    let content = fs::read_to_string(log_path)
        .with_context(|| format!("Failed to read log file at {}", log_path.display()))?;
    let all_lines: Vec<&str> = content.lines().collect();
    let start = all_lines.len().saturating_sub(line_count);
    Ok(all_lines[start..].join("\n"))
}
