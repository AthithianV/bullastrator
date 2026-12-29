use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use std::str::FromStr;
use strum_macros::Display;

use crate::models::workspace::WorkspacePermissionError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Display)]
pub enum ConnectionRole {
    #[strum(to_string = "EDITOR")]
    EDITOR,

    #[strum(to_string = "VIEWER")]
    VIEWER,
}

impl ConnectionRole {
    pub fn from_string(role: &str) -> Result<Self, WorkspacePermissionError> {
        role.parse()
    }

    pub fn level(self) -> u8 {
        match self {
            Self::VIEWER => 1,
            Self::EDITOR => 2,
        }
    }
}

impl FromStr for ConnectionRole {
    type Err = WorkspacePermissionError;

    fn from_str(role: &str) -> Result<Self, WorkspacePermissionError> {
        match role.trim().to_ascii_lowercase().as_str() {
            "editor" => Some(Self::EDITOR),
            "viewer" => Some(Self::VIEWER),
            _ => None,
        }
        .ok_or_else(|| WorkspacePermissionError::InvalidRole(role.to_string()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Display)]
pub enum AccessScope {
    #[strum(to_string = "SELECTED")]
    SELECTED,

    #[strum(to_string = "ALL")]
    ALL,
}

impl AccessScope {
    pub fn from_string(scope: &str) -> Result<Self, WorkspacePermissionError> {
        scope.parse()
    }
}

impl FromStr for AccessScope {
    type Err = WorkspacePermissionError;

    fn from_str(scope: &str) -> Result<Self, WorkspacePermissionError> {
        match scope.trim().to_ascii_uppercase().as_str() {
            "SELECTED" => Some(Self::SELECTED),
            "ALL" => Some(Self::ALL),
            _ => None,
        }
        .ok_or_else(|| {
            WorkspacePermissionError::InvalidRole(format!("Invalid access scope: {scope}"))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConnectionAccess {
    pub role: ConnectionRole,
    pub folder_scope: AccessScope,
    pub queue_scope: AccessScope,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Connection {
    pub id: String,
    pub workspace_id: String,
    pub name: String,
    pub last_synced_at: Option<NaiveDateTime>,
    #[sqlx(default)]
    pub is_syncing: bool,
    pub color: Option<String>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionDetails {
    pub id: String,
    pub workspace_id: String,
    pub name: String,
    pub host: String,
    pub port: i32,
    pub username: Option<String>,
    pub db: Option<i32>,
    pub is_tls_enabled: bool,
    #[sqlx(default)]
    pub is_syncing: bool,
    pub bullmq_prefix: Option<String>,
    pub color: Option<String>,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ConnectionCredentials {
    pub id: String,
    pub host: String,
    pub port: i32,
    pub username: Option<String>,
    pub db: Option<i32>,
    pub bullmq_prefix: Option<String>,
    pub is_tls_enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct InsecureConnectionCredentials {
    pub id: String,
    pub host: String,
    pub port: i32,
    pub password: Option<String>,
    pub username: Option<String>,
    pub db: Option<i32>,
    pub bullmq_prefix: Option<String>,
    pub is_tls_enabled: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateConnection {
    pub name: String,
    pub host: String,
    pub port: i32,
    pub username: Option<String>,
    pub password: Option<String>,
    pub db: Option<i32>,
    pub bullmq_prefix: Option<String>,
    pub color: Option<String>,
    pub label: Option<String>,
    pub is_tls_enabled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateConnection {
    pub name: Option<String>,
    pub host: Option<String>,
    pub port: Option<i32>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub db: Option<i32>,
    pub bullmq_prefix: Option<String>,
    pub color: Option<String>,
    pub label: Option<String>,
    pub is_tls_enabled: Option<bool>,
}
