use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    pub id: String,
    pub owner_id: Option<String>,
    pub name: String,
    pub color: Option<String>,
    pub active_tab_id: Option<String>,
    pub icon: Option<i32>,
    pub last_accessed_at: NaiveDateTime,
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWorkspace {
    pub name: String,
    pub color: Option<String>,
    pub icon: Option<i32>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateWorkspace {
    pub name: Option<String>,
    pub icon: Option<i32>,
    pub color: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum WorkspacePermissionError {
    #[error("You are not a member of this workspace")]
    NotMember,

    #[error("You do not have access to this connection")]
    NoConnectionAccess,

    #[error("You do not have access to this folder")]
    NoFolderAccess,

    #[error("You do not have access to this queue")]
    NoQueueAccess,

    #[error("Insufficient permissions: {required} role required, but you have {actual}")]
    InsufficientRole { required: String, actual: String },

    #[error("Invalid workspace role: {0}")]
    InvalidRole(String),

    /// A refusal that none of the variants above describe. It carries its own wording so
    /// the message at the call site is preserved; what matters is that it is *this type*,
    /// because that is how the HTTP layer tells a refusal from a bad request.
    #[error("{0}")]
    Denied(String),
}
