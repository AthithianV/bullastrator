export interface AuditTabParams {
  type: "AUDIT";
}

export interface AuditLog {
  id: string;
  workspaceId: string | null;
  userId: string | null;
  userEmail: string;
  connectionId: string | null;
  connectionName: string | null;
  queueName: string | null;
  action: string;
  resourceType: string;
  resourceId: string | null;
  summary: string;
  metadata: string | null;
  source: string;
  createdAt: number;
}

export interface AuditLogQuery {
  workspaceId?: string;
  connectionId?: string;
  queueName?: string;
  userId?: string;
  action?: string;
  resourceType?: string;
  source?: string;
  search?: string;
  limit?: number;
  offset?: number;
}

export interface AuditLogPage {
  items: AuditLog[];
  total: number;
  limit: number;
  offset: number;
}
