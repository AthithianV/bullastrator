use anyhow::{Context, Result, bail};
use bullastrator_storage::{
    models::{
        ConnectionRole, CreateFolder, CreateTab, Folder, FolderWithQueues, Queue, UpdateFolder,
        WorkspacePermissionError,
    },
    repositories::FolderRepository,
};

use crate::{
    models::{
        folder::{FolderQueuePage, ReadQueueWithCounts},
        job::QueueJobCounts,
    },
    services::{RedisConnection, job::JobService},
};

use super::{connection::ConnectionService, tab::TabService};

pub const DEFAULT_FOLDER_QUEUE_PAGE_SIZE: usize = 50;
pub const MAX_FOLDER_QUEUE_PAGE_SIZE: usize = 200;

fn filter_and_paginate_queues(
    mut queues: Vec<Queue>,
    search: Option<String>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> (Vec<Queue>, usize, usize, usize) {
    if let Some(needle) = search
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
    {
        queues.retain(|queue| queue.queue_name.to_lowercase().contains(&needle));
    }

    let total = queues.len();
    let limit = limit
        .unwrap_or(DEFAULT_FOLDER_QUEUE_PAGE_SIZE)
        .clamp(1, MAX_FOLDER_QUEUE_PAGE_SIZE);
    let offset = offset.unwrap_or(0);
    let page = queues.into_iter().skip(offset).take(limit).collect();

    (page, total, limit, offset)
}

#[derive(Clone)]
pub struct FolderService {
    repository: FolderRepository,
    connections: ConnectionService,
    tabs: TabService,
}

impl FolderService {
    pub fn new(
        repository: FolderRepository,
        connections: ConnectionService,
        tabs: TabService,
    ) -> Self {
        Self {
            repository,
            connections,
            tabs,
        }
    }

    async fn folder_for_user(
        &self,
        folder_id: &str,
        user_id: &str,
        required_role: ConnectionRole,
    ) -> Result<Folder> {
        let mut folder = self
            .repository
            .get_by_id(folder_id)
            .await?
            .context("Folder not found")?;
        let role = self
            .connections
            .authorize_folder(&folder.id, &folder.connection_id, user_id, required_role)
            .await?;
        folder.role = Some(role);
        Ok(folder)
    }

    pub async fn create(&self, user_id: &str, mut request: CreateFolder) -> Result<Folder> {
        self.connections
            .authorize_folder_management(&request.connection_id, user_id)
            .await?;
        request.user_id = Some(user_id.to_owned());
        let folder = self.repository.create(request).await?;
        let params = serde_json::json!({
            "connectionId": folder.connection_id.clone(),
            "folderName": folder.title.clone(),
            "type": "FOLDER",
            "folderId": folder.id.clone(),
        });

        self.tabs
            .create(
                user_id,
                CreateTab {
                    id: folder.id.clone(),
                    connection_id: Some(folder.connection_id.clone()),
                    user_id: None,
                    title: folder.title.clone(),
                    params: serde_json::to_string(&params)?,
                },
            )
            .await?;

        Ok(folder)
    }

    pub async fn list(&self, connection_id: &str, user_id: &str) -> Result<Vec<FolderWithQueues>> {
        let effective = self
            .connections
            .load_effective_access(connection_id, user_id)
            .await?;
        let mut folders = self.repository.get_all(connection_id).await?;
        if effective.is_admin {
            for item in &mut folders {
                item.folder.role = Some("ADMIN".to_string());
                for queue in &mut item.queues {
                    queue.role = Some("ADMIN".to_string());
                }
            }
            return Ok(folders);
        }

        folders.retain_mut(|item| {
            let Some(folder_role) = effective.folder_role(&item.folder.id, connection_id) else {
                return false;
            };
            item.folder.role = Some(folder_role.to_string());
            item.queues.retain_mut(|queue| {
                if let Some(queue_role) = effective.queue_role(&queue.id) {
                    queue.role = Some(queue_role.to_string());
                    true
                } else {
                    false
                }
            });
            true
        });
        Ok(folders)
    }

    pub async fn get(&self, folder_id: &str, user_id: &str) -> Result<Option<Folder>> {
        let Some(mut folder) = self.repository.get_by_id(folder_id).await? else {
            return Ok(None);
        };
        let role = self
            .connections
            .authorize_folder(
                &folder.id,
                &folder.connection_id,
                user_id,
                ConnectionRole::VIEWER,
            )
            .await?;
        folder.role = Some(role);
        Ok(Some(folder))
    }

    pub async fn update(
        &self,
        folder_id: &str,
        user_id: &str,
        request: UpdateFolder,
    ) -> Result<Folder> {
        let _folder = self
            .folder_for_user(folder_id, user_id, ConnectionRole::EDITOR)
            .await?;
        if request.title.trim().is_empty() {
            bail!("Folder title cannot be empty");
        }
        let title = request.title.trim().to_owned();
        let updated_folder = self.repository.update(folder_id, &title).await?;

        self.tabs.rename_tabs(folder_id, &title).await?;

        Ok(updated_folder)
    }

    pub async fn delete(&self, folder_id: &str, user_id: &str) -> Result<u64> {
        let _folder = self
            .folder_for_user(folder_id, user_id, ConnectionRole::EDITOR)
            .await?;
        self.repository.delete(folder_id).await
    }

    pub async fn queues(
        &self,
        folder_id: &str,
        user_id: &str,
        redis: &RedisConnection,
        search: Option<String>,
        limit: Option<usize>,
        offset: Option<usize>,
    ) -> Result<FolderQueuePage> {
        let folder = self
            .folder_for_user(folder_id, user_id, ConnectionRole::VIEWER)
            .await?;
        let effective = self
            .connections
            .load_effective_access(&folder.connection_id, user_id)
            .await?;

        let mut queues_of_folders = self.repository.get_queues_for_folder(&folder.id).await?;
        if effective.is_admin {
            for queue in &mut queues_of_folders {
                queue.role = Some("ADMIN".to_string());
            }
        } else {
            queues_of_folders.retain_mut(|queue| {
                if let Some(role) = effective.queue_role(&queue.id) {
                    queue.role = Some(role.to_string());
                    true
                } else {
                    false
                }
            });
        }

        let (page_queues, total, limit, offset) =
            filter_and_paginate_queues(queues_of_folders, search, limit, offset);

        if page_queues.is_empty() {
            return Ok(FolderQueuePage {
                items: vec![],
                total,
                limit,
                offset,
            });
        }

        let queue_names: Vec<&str> = page_queues.iter().map(|q| q.queue_name.as_str()).collect();

        let job_service =
            JobService::for_user(redis, &self.connections, user_id, ConnectionRole::VIEWER).await?;

        let job_counts = job_service
            .get_job_count_in_queue_service(queue_names)
            .await?;

        let counts_map: std::collections::HashMap<String, QueueJobCounts> = job_counts
            .into_iter()
            .map(|c| (c.queue_name.clone(), c))
            .collect();

        let items: Vec<ReadQueueWithCounts> = page_queues
            .into_iter()
            .map(|q| {
                let name = q.queue_name.clone();
                ReadQueueWithCounts {
                    counts: counts_map.get(&name).cloned().unwrap_or(QueueJobCounts {
                        queue_name: name,
                        ..Default::default()
                    }),
                    queue: q,
                }
            })
            .collect();

        Ok(FolderQueuePage {
            items,
            total,
            limit,
            offset,
        })
    }

    pub async fn toggle_queue(
        &self,
        folder_id: &str,
        queue_id: &str,
        user_id: &str,
    ) -> Result<bool> {
        let folder = self
            .folder_for_user(folder_id, user_id, ConnectionRole::EDITOR)
            .await?;

        // Folder membership drives inherited queue permissions, so editing a folder must
        // not become a way to grant yourself access to a queue you cannot already edit,
        // nor to pull in a queue from another connection.
        let queue_connection_id = self
            .repository
            .get_queue_connection_id(queue_id)
            .await?
            .context("Queue not found")?;
        if queue_connection_id != folder.connection_id {
            return Err(WorkspacePermissionError::Denied(
                "Queue does not belong to this folder's connection".into(),
            )
            .into());
        }

        let effective = self
            .connections
            .load_effective_access(&folder.connection_id, user_id)
            .await?;
        if !effective.can_manage_folders() {
            let queue_role = effective
                .queue_role(queue_id)
                .ok_or(WorkspacePermissionError::NoQueueAccess)?;
            if queue_role.level() < ConnectionRole::EDITOR.level() {
                return Err(WorkspacePermissionError::Denied(
                    "Editor access to this queue is required to change its folders".into(),
                )
                .into());
            }
        }

        self.repository
            .toggle_queue_in_folder(folder_id, queue_id)
            .await
    }

    pub async fn reorder(
        &self,
        folder_id: &str,
        queue_ids: Vec<String>,
        user_id: &str,
    ) -> Result<()> {
        let _folder = self
            .folder_for_user(folder_id, user_id, ConnectionRole::EDITOR)
            .await?;
        self.repository.reorder_queues(folder_id, &queue_ids).await
    }

    pub async fn reorder_folders(
        &self,
        connection_id: &str,
        folder_ids: Vec<String>,
        user_id: &str,
    ) -> Result<()> {
        self.connections
            .authorize_folder_management(connection_id, user_id)
            .await?;
        self.repository
            .reorder_folders(connection_id, &folder_ids)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(name: &str) -> Queue {
        Queue {
            id: name.to_string(),
            connection_id: "conn-1".to_string(),
            queue_name: name.to_string(),
            role: None,
        }
    }

    #[test]
    fn filters_and_paginates_folder_queues() {
        let queues = (0..12)
            .map(|i| {
                if i % 2 == 0 {
                    queue(&format!("email-queue-{i}"))
                } else {
                    queue(&format!("billing-queue-{i}"))
                }
            })
            .collect::<Vec<_>>();

        let (page, total, limit, offset) =
            filter_and_paginate_queues(queues.clone(), None, Some(5), Some(5));
        assert_eq!(total, 12);
        assert_eq!(limit, 5);
        assert_eq!(offset, 5);
        assert_eq!(page.len(), 5);
        assert_eq!(page[0].queue_name, "billing-queue-5");

        let (filtered, filtered_total, _, _) =
            filter_and_paginate_queues(queues, Some(" EMAIL ".to_string()), Some(2), Some(2));
        assert_eq!(filtered_total, 6);
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered[0].queue_name, "email-queue-4");
        assert_eq!(filtered[1].queue_name, "email-queue-6");
    }

    #[test]
    fn clamps_limit_and_handles_offset_past_end() {
        let queues = vec![queue("a"), queue("b")];
        let (page, total, limit, offset) =
            filter_and_paginate_queues(queues.clone(), None, Some(0), Some(0));
        assert_eq!(total, 2);
        assert_eq!(limit, 1);
        assert_eq!(offset, 0);
        assert_eq!(page.len(), 1);

        let (empty, total_empty, limit_clamped, _) =
            filter_and_paginate_queues(queues, None, Some(999), Some(10));
        assert_eq!(total_empty, 2);
        assert_eq!(limit_clamped, MAX_FOLDER_QUEUE_PAGE_SIZE);
        assert!(empty.is_empty());
    }
}
