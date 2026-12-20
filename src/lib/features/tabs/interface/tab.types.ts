import type { AuditTabParams } from "../../audit/interface/audit.types";
import type { FolderTabParams } from "../../folder/interface/folder.types";
import type { QueueTabParams } from "queue/interface/queue.types";

export type TabParams = QueueTabParams | FolderTabParams | AuditTabParams;

export interface ReadTabModel {
  id: string;
  workspaceId: string;
  connectionId: string | null;

  title: string;
  params: TabParams;

  isActive: boolean;
  isDirty: boolean;
  isPinned: boolean;
  isPreview: boolean;

  connectionColor?: string;
  connectionLabel?: string;

  rank: number;
}

export interface CreateTabModel {
  id: string;
  connectionId?: string | null;

  title: string;
  params: TabParams;

  isPreview?: boolean | null;
}

export interface UpdateTabModel {
  title?: string | null;
  params?: QueueTabParams | null;
  rank?: number | null;

  isActive?: boolean | null;
  isDirty?: boolean | null;
  isPinned?: boolean | null;
  isPreview?: boolean | null;
}
