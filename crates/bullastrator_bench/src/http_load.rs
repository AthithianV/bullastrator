use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use anyhow::{Result, bail};
use http_body_util::{BodyExt, Empty};
use hyper::{Method, Request, StatusCode, body::Bytes, client::conn::http1};
use hyper_util::rt::TokioIo;
use tokio::net::TcpStream;

use crate::types::HttpLoadResult;

pub async fn wait_for_health(port: u16, timeout: Duration) -> Result<f64> {
    let addr: SocketAddr = SocketAddr::from(([127, 0, 0, 1], port));
    let start = Instant::now();
    let deadline = start + timeout;

    while Instant::now() < deadline {
        if let Ok(Ok(stream)) =
            tokio::time::timeout(Duration::from_millis(250), TcpStream::connect(addr)).await
        {
            let io = TokioIo::new(stream);
            if let Ok((mut sender, conn)) = http1::handshake(io).await {
                let conn_task = tokio::spawn(conn);
                let req = Request::builder()
                    .method(Method::GET)
                    .uri("/health")
                    .header("host", format!("127.0.0.1:{port}"))
                    .header("connection", "close")
                    .body(Empty::<Bytes>::new());

                if let Ok(req) = req {
                    if let Ok(Ok(resp)) =
                        tokio::time::timeout(Duration::from_millis(250), sender.send_request(req))
                            .await
                    {
                        let status = resp.status();
                        let _ = resp.into_body().collect().await;
                        conn_task.abort();
                        if status == StatusCode::OK {
                            return Ok(start.elapsed().as_secs_f64() * 1000.0);
                        }
                    } else {
                        conn_task.abort();
                    }
                } else {
                    conn_task.abort();
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }

    bail!(
        "Server did not respond 200 on 127.0.0.1:{port}/health within {:.1}s",
        timeout.as_secs_f64(),
    )
}

pub async fn run_http_load(
    port: u16,
    path: String,
    duration: Duration,
    concurrency: usize,
    stop: Arc<AtomicBool>,
) -> HttpLoadResult {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let host_header = format!("127.0.0.1:{port}");
    let deadline = Instant::now() + duration;
    let started = Instant::now();

    let mut handles = Vec::with_capacity(concurrency);
    for _ in 0..concurrency {
        let path = path.clone();
        let host = host_header.clone();
        let stop = Arc::clone(&stop);
        handles.push(tokio::spawn(async move {
            worker_loop(addr, &host, &path, deadline, &stop).await
        }));
    }

    let mut latencies_ns = Vec::new();
    let mut errors: u64 = 0;

    for handle in handles {
        if let Ok((lats, errs)) = handle.await {
            latencies_ns.extend(lats);
            errors = errors.saturating_add(errs);
        }
    }

    let elapsed = started.elapsed().as_secs_f64().max(0.001);
    latencies_ns.sort_unstable();
    let ok = latencies_ns.len() as u64;

    let min_ms = latencies_ns.first().copied().map(ns_to_ms).unwrap_or(0.0);
    let max_ms = latencies_ns.last().copied().map(ns_to_ms).unwrap_or(0.0);
    let mean_ms = if latencies_ns.is_empty() {
        0.0
    } else {
        let sum: u128 = latencies_ns.iter().map(|&n| u128::from(n)).sum();
        (sum as f64 / latencies_ns.len() as f64) / 1_000_000.0
    };

    HttpLoadResult {
        path,
        concurrency,
        duration_s: round2(elapsed),
        requests_ok: ok,
        requests_err: errors,
        rps: round1(ok as f64 / elapsed),
        min_ms: round3(min_ms),
        mean_ms: round3(mean_ms),
        p50_ms: round3(percentile_ms(&latencies_ns, 50.0)),
        p95_ms: round3(percentile_ms(&latencies_ns, 95.0)),
        p99_ms: round3(percentile_ms(&latencies_ns, 99.0)),
        p999_ms: round3(percentile_ms(&latencies_ns, 99.9)),
        max_ms: round3(max_ms),
    }
}

async fn worker_loop(
    addr: SocketAddr,
    host: &str,
    path: &str,
    deadline: Instant,
    stop: &AtomicBool,
) -> (Vec<u64>, u64) {
    let mut latencies_ns = Vec::new();
    let mut errors: u64 = 0;
    let mut sender: Option<(
        http1::SendRequest<Empty<Bytes>>,
        tokio::task::JoinHandle<()>,
    )> = None;

    while !stop.load(Ordering::Relaxed) && Instant::now() < deadline {
        if sender.is_none() {
            match connect_http1(addr).await {
                Ok(pair) => sender = Some(pair),
                Err(_) => {
                    errors = errors.saturating_add(1);
                    tokio::time::sleep(Duration::from_millis(5)).await;
                    continue;
                }
            }
        }

        let Some((tx, conn_handle)) = sender.take() else {
            continue;
        };

        if tx.is_closed() {
            conn_handle.abort();
            continue;
        }

        let req = match Request::builder()
            .method(Method::GET)
            .uri(path)
            .header("host", host)
            .header("connection", "keep-alive")
            .body(Empty::<Bytes>::new())
        {
            Ok(req) => req,
            Err(_) => {
                conn_handle.abort();
                errors = errors.saturating_add(1);
                continue;
            }
        };

        let mut tx = tx;
        let t0 = Instant::now();
        let res = tokio::time::timeout(Duration::from_secs(2), tx.send_request(req)).await;
        match res {
            Ok(Ok(resp)) => {
                let status = resp.status();
                let body_ok = resp.into_body().collect().await.is_ok();
                let dt_ns = t0.elapsed().as_nanos().min(u128::from(u64::MAX)) as u64;
                if status == StatusCode::OK && body_ok {
                    latencies_ns.push(dt_ns);
                    sender = Some((tx, conn_handle));
                } else {
                    errors = errors.saturating_add(1);
                    conn_handle.abort();
                }
            }
            _ => {
                errors = errors.saturating_add(1);
                conn_handle.abort();
            }
        }
    }

    if let Some((_, conn_handle)) = sender {
        conn_handle.abort();
    }

    (latencies_ns, errors)
}

async fn connect_http1(
    addr: SocketAddr,
) -> Result<(
    http1::SendRequest<Empty<Bytes>>,
    tokio::task::JoinHandle<()>,
)> {
    let stream = TcpStream::connect(addr).await?;
    let _ = stream.set_nodelay(true);
    let io = TokioIo::new(stream);
    let (sender, conn) = http1::handshake(io).await?;
    let handle = tokio::spawn(async move {
        let _ = conn.await;
    });
    Ok((sender, handle))
}

pub fn percentile_ms(sorted_ns: &[u64], pct: f64) -> f64 {
    if sorted_ns.is_empty() {
        return 0.0;
    }
    let idx = ((pct / 100.0) * (sorted_ns.len() - 1) as f64)
        .round()
        .clamp(0.0, (sorted_ns.len() - 1) as f64) as usize;
    sorted_ns.get(idx).copied().map(ns_to_ms).unwrap_or(0.0)
}

fn ns_to_ms(ns: u64) -> f64 {
    ns as f64 / 1_000_000.0
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

#[cfg(test)]
mod tests {
    use super::percentile_ms;

    #[test]
    fn computes_percentiles_accurately() {
        let samples: Vec<u64> = (1..=101).map(|ms| ms * 1_000_000).collect();
        assert!((percentile_ms(&samples, 0.0) - 1.0).abs() < f64::EPSILON);
        assert!((percentile_ms(&samples, 50.0) - 51.0).abs() < f64::EPSILON);
        assert!((percentile_ms(&samples, 95.0) - 96.0).abs() < f64::EPSILON);
        assert!((percentile_ms(&samples, 99.0) - 100.0).abs() < f64::EPSILON);
        assert!((percentile_ms(&samples, 100.0) - 101.0).abs() < f64::EPSILON);
        assert_eq!(percentile_ms(&[], 50.0), 0.0);
    }
}
