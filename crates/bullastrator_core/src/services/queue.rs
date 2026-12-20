use anyhow::{Context, Result};
use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::bull_drivers::bullmq_driver_v5::BullmqV5Driver;
use crate::bull_drivers::driver_registry::BullmqDriver;

use bullastrator_storage::repositories::QueueRepository;

use super::RedisConnection;
use super::connection::ConnectionService;
use bullastrator_storage::models::ConnectionRole;

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct QueueWorker {
    pub id: String,
    pub addr: String,
    pub ip: String,
    pub port: String,
    pub age_secs: u64,
    pub idle_secs: u64,
    pub cmd: String,
    pub flags: String,
    pub db: u64,
    pub raw_name: String,
    pub worker_name: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct QueueDetails {
    pub name: String,
    pub is_paused: bool,
    pub version: String,
    pub prefix: String,
    pub active_workers: usize,
}

#[derive(Clone)]
pub struct QueueService {
    redis: RedisConnection,
    repository: QueueRepository,
    connections: ConnectionService,
}

impl QueueService {
    pub fn new(
        redis: RedisConnection,
        repository: QueueRepository,
        connections: ConnectionService,
    ) -> Self {
        Self {
            redis,
            repository,
            connections,
        }
    }

    async fn authorize(&self, user_id: &str, role: ConnectionRole) -> Result<()> {
        self.connections
            .authorize(&self.redis.connection_id, user_id, role)
            .await
            .map(|_| ())
    }

    #[tracing::instrument(skip(self), fields(connection_id = %self.redis.connection_id), err)]
    pub async fn sync_queues(&self, user_id: &str) -> Result<Vec<String>> {
        self.connections
            .authorize_admin(&self.redis.connection_id, user_id)
            .await?;
        let _sync_lock_guard = self
            .connections
            .acquire_sync_lock(&self.redis.connection_id)?;

        tracing::debug!("discovering BullMQ queues");
        let mut connection = self
            .redis
            .pool
            .get()
            .await
            .map_err(|error| anyhow::anyhow!("Connection failed: {error:#}"))?;
        let pattern = format!("{}:*:meta", self.redis.prefix);
        let key_prefix = format!("{}:", self.redis.prefix);
        let mut cursor = 0_u64;
        let mut names = std::collections::HashSet::new();
        loop {
            let (next, keys): (u64, Vec<String>) = redis::cmd("SCAN")
                .arg(cursor)
                .arg("MATCH")
                .arg(&pattern)
                .arg("COUNT")
                .arg(5000)
                .query_async(&mut *connection)
                .await?;
            let mut batch_names = Vec::new();
            for key in keys {
                if let Some(name) = key
                    .strip_prefix(&key_prefix)
                    .and_then(|v| v.strip_suffix(":meta"))
                {
                    if names.insert(name.to_string()) {
                        batch_names.push(name.to_string());
                    }
                }
            }
            if !batch_names.is_empty() {
                batch_names.sort();
                self.repository
                    .sync_all_queues(&self.redis.connection_id, &batch_names, false)
                    .await?;
            }
            cursor = next;
            if cursor == 0 {
                break;
            }
        }
        let mut result: Vec<_> = names.into_iter().collect();
        result.sort();
        self.repository
            .sync_all_queues(&self.redis.connection_id, &result, true)
            .await?;
        Ok(result)
    }

    pub async fn list_queues(
        &self,
        user_id: &str,
    ) -> Result<Vec<bullastrator_storage::models::Queue>> {
        self.authorize(user_id, ConnectionRole::VIEWER).await?;
        self.repository
            .get_all_by_connection(&self.redis.connection_id)
            .await
    }

    #[tracing::instrument(skip(self), fields(connection_id = %self.redis.connection_id, queue = %queue_name, paused = should_pause), err)]
    pub async fn pause_queue_service(
        &self,
        queue_name: &str,
        should_pause: bool,
        user_id: &str,
    ) -> Result<String> {
        self.authorize(user_id, ConnectionRole::EDITOR).await?;
        tracing::info!("updating queue pause state");

        let arg = if should_pause { "paused" } else { "resumed" };

        let (script_content, key_gen) = BullmqV5Driver.pause();
        let keys = key_gen(&self.redis.prefix, queue_name, should_pause);
        let script = redis::Script::new(script_content);
        let mut redis_conn = self
            .redis
            .pool
            .get()
            .await
            .context("Failed to get Redis connection")?;

        let result: redis::RedisResult<Option<i32>> = script
            .key(keys)
            .arg(arg)
            .invoke_async(&mut redis_conn)
            .await;

        let _: Option<i32> = result.map_err(|error| {
            tracing::error!(?error, queue_name, "Redis pause/resume failed");
            error
        })?;

        Ok(arg.to_string())
    }

    #[tracing::instrument(skip(self), fields(connection_id = %self.redis.connection_id, queue = %queue_name), err)]
    pub async fn get_queue_details_service(
        &self,
        queue_name: &str,
        user_id: &str,
    ) -> Result<QueueDetails> {
        self.authorize(user_id, ConnectionRole::VIEWER).await?;
        tracing::debug!("loading queue details");
        let mut redis_conn = self.redis.pool.get().await.context("Connection Failed!")?;

        let prefix = format!("{}:{}", self.redis.prefix, queue_name);
        let meta_key = format!("{}:meta", prefix);

        let mut pipe = redis::pipe();
        pipe.hgetall(&meta_key); // Get all metadata fields

        let (meta,): (HashMap<String, String>,) = pipe.query_async(&mut redis_conn).await?;

        let worker_count = match redis::cmd("CLIENT")
            .arg("LIST")
            .query_async::<String>(&mut redis_conn)
            .await
        {
            Ok(list) => {
                let db = self.redis.bullmq_options.db.unwrap_or(0);
                parse_queue_workers(&list, &self.redis.prefix, queue_name, db).len()
            }
            Err(error) => {
                tracing::debug!(?error, "CLIENT LIST unavailable for active worker count");
                0
            }
        };

        // 2. Extract specific values from metadata
        let is_paused = meta.get("paused").map(|v| v == "1").unwrap_or(false);
        let bull_version = meta
            .get("version")
            .cloned()
            .unwrap_or_else(|| "unknown".to_string());
        let prefix = meta
            .get("prefix")
            .cloned()
            .unwrap_or_else(|| "unknown".to_string());

        Ok(QueueDetails {
            name: queue_name.to_string(),
            prefix,
            is_paused,
            version: bull_version,
            active_workers: worker_count,
        })
    }

    #[tracing::instrument(skip(self), fields(connection_id = %self.redis.connection_id, queue = %queue_name), err)]
    pub async fn get_queue_workers_service(
        &self,
        queue_name: &str,
        user_id: &str,
    ) -> Result<Vec<QueueWorker>> {
        self.authorize(user_id, ConnectionRole::VIEWER).await?;
        tracing::debug!("loading queue workers");
        let mut redis_conn = self.redis.pool.get().await.context("Connection Failed!")?;

        let list: String = redis::cmd("CLIENT")
            .arg("LIST")
            .query_async(&mut redis_conn)
            .await
            .context(
                "Unable to list workers (Redis CLIENT LIST may be disabled by server ACLs)",
            )?;

        let db = self.redis.bullmq_options.db.unwrap_or(0);
        Ok(parse_queue_workers(
            &list,
            &self.redis.prefix,
            queue_name,
            db,
        ))
    }
}

fn split_addr(addr: &str) -> (String, String) {
    if let Some((ip, port)) = addr.rsplit_once(':') {
        let ip = ip
            .strip_prefix('[')
            .and_then(|v| v.strip_suffix(']'))
            .unwrap_or(ip);
        (ip.to_string(), port.to_string())
    } else {
        (addr.to_string(), String::new())
    }
}

pub fn parse_queue_workers(list: &str, prefix: &str, queue_name: &str, db: u8) -> Vec<QueueWorker> {
    let encoded_name = BASE64_STANDARD.encode(queue_name);
    let unnamed = format!("{prefix}:{encoded_name}");
    let named_prefix = format!("{unnamed}:w:");
    let target_db = db as u64;
    let mut workers = Vec::new();

    for line in list.split(['\r', '\n']).filter(|l| !l.is_empty()) {
        let mut fields: HashMap<&str, &str> = HashMap::new();
        for pair in line.split(' ') {
            if let Some((key, value)) = pair.split_once('=') {
                fields.insert(key, value);
            }
        }

        let client_db = fields
            .get("db")
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(target_db);
        if client_db != target_db {
            continue;
        }

        let raw_name = fields.get("name").copied().unwrap_or_default();
        if raw_name.is_empty() {
            continue;
        }

        let worker_name = if raw_name == unnamed {
            None
        } else if let Some(suffix) = raw_name.strip_prefix(&named_prefix) {
            (!suffix.is_empty()).then(|| suffix.to_string())
        } else {
            continue;
        };

        let addr = fields.get("addr").copied().unwrap_or_default().to_string();
        let (ip, port) = split_addr(&addr);

        workers.push(QueueWorker {
            id: fields.get("id").copied().unwrap_or_default().to_string(),
            addr,
            ip,
            port,
            age_secs: fields
                .get("age")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0),
            idle_secs: fields
                .get("idle")
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0),
            cmd: fields.get("cmd").copied().unwrap_or_default().to_string(),
            flags: fields.get("flags").copied().unwrap_or_default().to_string(),
            db: client_db,
            raw_name: raw_name.to_string(),
            worker_name,
        });
    }

    workers.sort_by(|a, b| b.age_secs.cmp(&a.age_secs).then_with(|| a.id.cmp(&b.id)));
    workers
}
