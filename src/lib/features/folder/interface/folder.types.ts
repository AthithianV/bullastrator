import type {
  ReadQueueModel,
  ReadQueueWithCounts,
} from "queue/interface/queue.types";

export interface FolderQueuePage {
  items: ReadQueueWithCounts[];
  total: number;
  limit: number;
  offset: number;
}

export interface ReadFolderModel {
  connectionId: string;
  title: string;
  id: string;
  role?: "ADMIN" | "EDITOR" | "VIEWER";
}

export interface ReadFolderWithQueuesModel {
  connectionId: string;
  title: string;
  id: string;
  role?: "ADMIN" | "EDITOR" | "VIEWER";
  queues: ReadQueueModel[];
}

export interface CreateFolderModel {
  connectionId: string;
  title: string;
}

export interface ReadFolderQueueModel {
  queueId: string;
  folderId: string;
}

export interface FolderTabParams {
  type?: "FOLDER";
  connectionId: string;
  folderId: string;
  folderName: string;
}
