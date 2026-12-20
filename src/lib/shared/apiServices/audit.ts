import type { WebCommand } from ".";

export const AUDIT_ROUTES: Record<string, WebCommand> = {
  get_audit_logs: {
    method: "GET",
    path: () => "/audit-logs",
    query: (args) => ({
      workspaceId: args.query?.workspaceId,
      connectionId: args.query?.connectionId,
      queueName: args.query?.queueName,
      userId: args.query?.userId,
      action: args.query?.action,
      resourceType: args.query?.resourceType,
      source: args.query?.source,
      search: args.query?.search,
      limit: args.query?.limit,
      offset: args.query?.offset,
    }),
  },
  clear_audit_logs: {
    method: "DELETE",
    path: () => "/audit-logs",
    query: (args) => ({
      workspaceId: args.workspaceId,
    }),
  },
};
