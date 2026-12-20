use bullastrator_core::models::job::{JobFilterType, JobStatus, RetryJobStatus};

use serde::{Deserialize, Deserializer};

fn deserialize_filters<'de, D>(deserializer: D) -> Result<Vec<JobFilterType>, D::Error>
where
    D: Deserializer<'de>,
{
    let filters = String::deserialize(deserializer)?;

    if filters.trim().is_empty() {
        return Ok(Vec::new());
    }

    serde_json::from_str(&filters).map_err(serde::de::Error::custom)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JobStatusQuery {
    pub status: JobStatus,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JobSearchRequest {
    pub status: JobStatus,
    #[serde(default, deserialize_with = "deserialize_filters")]
    pub filters: Vec<JobFilterType>,
    pub cursor: Option<usize>,
    pub limit: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JobDataRequest {
    pub job_ids: Vec<String>,
    pub status: JobStatus,
    pub start: Option<i32>,
    pub end: Option<i32>,
    #[serde(default)]
    pub include_failed_reason: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateJobRequest {
    pub job_id: String,
    pub data: serde_json::Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JobCountsRequest {
    pub queue_names: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RetryJobsRequest {
    pub job_ids: Vec<String>,
    pub status: RetryJobStatus,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JobIdsRequest {
    pub job_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeleteJobsRequest {
    pub job_ids: Vec<String>,
    pub remove_children: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RetryAllRequest {
    pub status: RetryJobStatus,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeleteStateRequest {
    pub state: JobStatus,
    pub remove_children: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RetryFilteredRequest {
    pub filters: Vec<JobFilterType>,
    pub status: RetryJobStatus,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PromoteFilteredRequest {
    pub filters: Vec<JobFilterType>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeleteFilteredRequest {
    pub state: JobStatus,
    pub filters: Vec<JobFilterType>,
    pub remove_children: bool,
}
