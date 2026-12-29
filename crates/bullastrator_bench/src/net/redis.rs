use std::{
    collections::HashMap,
    net::SocketAddr,
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
    net::TcpStream,
};

use crate::models::RedisCommandDelta;

#[derive(Debug, Clone, Default)]
pub struct CommandStat {
    pub calls: u64,
    pub usec: u64,
}

#[derive(Debug, Clone, Default)]
pub struct RedisSnapshot {
    pub commands: HashMap<String, CommandStat>,
    pub used_memory_bytes: Option<u64>,
}

pub struct EphemeralRedis {
    child: Child,
    pub host: String,
}

impl EphemeralRedis {
    pub async fn start(port: u16) -> Result<Self> {
        let mut child = Command::new("redis-server")
            .args([
                "--bind",
                "127.0.0.1",
                "--port",
                &port.to_string(),
                "--save",
                "",
                "--appendonly",
                "no",
                "--loglevel",
                "warning",
                "--slowlog-log-slower-than",
                "1000",
                "--slowlog-max-len",
                "128",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .context("Failed to spawn redis-server (is Redis installed or pass --redis-host/--redis-port?)")?;

        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            if let Ok(Some(exit)) = child.try_wait() {
                bail!("redis-server exited prematurely with status {exit}");
            }
            if send_command("127.0.0.1", port, &["PING"]).await.is_ok() {
                return Ok(Self {
                    child,
                    host: "127.0.0.1".to_string(),
                });
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }

        let _ = child.kill();
        let _ = child.wait();
        bail!("redis-server did not respond to PING on 127.0.0.1:{port} within 5s");
    }
}

impl Drop for EphemeralRedis {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub async fn snapshot(host: &str, port: u16) -> Result<RedisSnapshot> {
    let cmd_raw = send_command(host, port, &["INFO", "commandstats"]).await?;
    let mem_raw = send_command(host, port, &["INFO", "memory"]).await?;
    Ok(RedisSnapshot {
        commands: parse_commandstats(&cmd_raw),
        used_memory_bytes: parse_used_memory(&mem_raw),
    })
}

pub async fn reset_slowlog(host: &str, port: u16) {
    let _ = send_command(host, port, &["SLOWLOG", "RESET"]).await;
}

pub async fn slowlog_len(host: &str, port: u16) -> u64 {
    send_command(host, port, &["SLOWLOG", "LEN"])
        .await
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

pub fn command_deltas(
    before: &RedisSnapshot,
    after: &RedisSnapshot,
    limit: usize,
) -> Vec<RedisCommandDelta> {
    let mut deltas = Vec::new();
    for (cmd, post) in &after.commands {
        let pre = before.commands.get(cmd).cloned().unwrap_or_default();
        let calls = post.calls.saturating_sub(pre.calls);
        let usec = post.usec.saturating_sub(pre.usec);
        if calls == 0 {
            continue;
        }
        // Ignore our own benchmark telemetry commands.
        if cmd == "info" || cmd == "slowlog" || cmd == "ping" {
            continue;
        }
        deltas.push(RedisCommandDelta {
            command: cmd.clone(),
            calls,
            usec,
            usec_per_call: round2(usec as f64 / calls as f64),
        });
    }
    deltas.sort_by(|a, b| b.usec.cmp(&a.usec).then_with(|| b.calls.cmp(&a.calls)));
    deltas.truncate(limit);
    deltas
}

pub fn parse_commandstats(raw: &str) -> HashMap<String, CommandStat> {
    let mut map = HashMap::new();
    for line in raw.lines() {
        let Some(rest) = line.strip_prefix("cmdstat_") else {
            continue;
        };
        let Some((name, metrics)) = rest.split_once(':') else {
            continue;
        };
        let mut calls = 0_u64;
        let mut usec = 0_u64;
        for part in metrics.trim().split(',') {
            if let Some(val) = part.strip_prefix("calls=") {
                calls = val.parse().unwrap_or(0);
            } else if let Some(val) = part.strip_prefix("usec=") {
                usec = val.parse().unwrap_or(0);
            }
        }
        map.insert(name.to_string(), CommandStat { calls, usec });
    }
    map
}

pub fn parse_used_memory(raw: &str) -> Option<u64> {
    for line in raw.lines() {
        if let Some(val) = line.strip_prefix("used_memory:") {
            return val.trim().parse().ok();
        }
    }
    None
}

pub async fn send_command(host: &str, port: u16, args: &[&str]) -> Result<String> {
    let addr: SocketAddr = format!("{host}:{port}")
        .parse()
        .with_context(|| format!("Invalid Redis address {host}:{port}"))?;
    let mut stream = tokio::time::timeout(Duration::from_secs(2), TcpStream::connect(addr))
        .await
        .context("Timed out connecting to Redis")?
        .context("Failed to connect to Redis")?;

    let mut payload = format!("*{}\r\n", args.len());
    for arg in args {
        payload.push_str(&format!("${}\r\n{arg}\r\n", arg.len()));
    }
    stream
        .write_all(payload.as_bytes())
        .await
        .context("Failed to write Redis command")?;

    let mut reader = BufReader::new(stream);
    let mut header = String::new();
    reader
        .read_line(&mut header)
        .await
        .context("Failed to read Redis response header")?;

    let trimmed = header.trim_end_matches(['\r', '\n']);
    if let Some(simple) = trimmed.strip_prefix('+') {
        return Ok(simple.to_string());
    }
    if let Some(int_str) = trimmed.strip_prefix(':') {
        return Ok(int_str.to_string());
    }
    if let Some(err) = trimmed.strip_prefix('-') {
        bail!("Redis error: {err}");
    }
    if let Some(len_str) = trimmed.strip_prefix('$') {
        let len: isize = len_str
            .parse()
            .with_context(|| format!("Invalid RESP bulk length: {len_str}"))?;
        if len < 0 {
            return Ok(String::new());
        }
        let mut buf = vec![0_u8; len as usize + 2];
        reader
            .read_exact(&mut buf)
            .await
            .context("Failed to read RESP bulk body")?;
        buf.truncate(len as usize);
        return Ok(String::from_utf8_lossy(&buf).into_owned());
    }

    bail!("Unexpected RESP response: {trimmed}");
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::{command_deltas, parse_commandstats, parse_used_memory};

    #[test]
    fn parses_commandstats_and_diffs() {
        let pre_raw = "# Commandstats\r\ncmdstat_evalsha:calls=10,usec=500,usec_per_call=50.00\r\ncmdstat_info:calls=1,usec=10,usec_per_call=10.00\r\n";
        let post_raw = "# Commandstats\r\ncmdstat_evalsha:calls=35,usec=2500,usec_per_call=71.43\r\ncmdstat_scan:calls=4,usec=800,usec_per_call=200.00\r\ncmdstat_info:calls=2,usec=20,usec_per_call=10.00\r\n";

        let pre = super::RedisSnapshot {
            commands: parse_commandstats(pre_raw),
            used_memory_bytes: parse_used_memory("used_memory:1048576\r\n"),
        };
        let post = super::RedisSnapshot {
            commands: parse_commandstats(post_raw),
            used_memory_bytes: parse_used_memory("used_memory:2097152\r\n"),
        };

        assert_eq!(pre.used_memory_bytes, Some(1_048_576));
        let deltas = command_deltas(&pre, &post, 10);
        assert_eq!(deltas.len(), 2);
        assert_eq!(deltas[0].command, "evalsha");
        assert_eq!(deltas[0].calls, 25);
        assert_eq!(deltas[0].usec, 2000);
        assert_eq!(deltas[1].command, "scan");
        assert_eq!(deltas[1].calls, 4);
    }
}
