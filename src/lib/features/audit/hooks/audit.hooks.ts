import {
  createInfiniteQuery,
  createMutation,
  useQueryClient,
} from "@tanstack/svelte-query";
import { invokeWrapper } from "shared/helpers/invokeWrapper";
import { confirmAction } from "shared/helpers/confirmAction";
import { toast } from "svelte-sonner";
import type { AuditLogPage, AuditLogQuery } from "../interface/audit.types";

export const AUDIT_LOG_QUERY_KEY = ["audit_logs"];
export const AUDIT_LOG_PAGE_SIZE = 50;

export const useGetAuditLogs = (query: () => AuditLogQuery) => {
  return createInfiniteQuery<AuditLogPage, Error>(() => {
    const current = query();
    return {
      queryKey: [...AUDIT_LOG_QUERY_KEY, current],
      initialPageParam: 0,
      queryFn: ({ pageParam }) =>
        invokeWrapper<AuditLogPage>(
          "get_audit_logs",
          {
            query: {
              ...current,
              limit: AUDIT_LOG_PAGE_SIZE,
              offset: Number(pageParam) || 0,
            },
          },
          {
            shouldToast: false,
            errorMessage: "Failed to load audit logs",
            shouldLogResult: false,
          },
        ),
      getNextPageParam: (lastPage) => {
        const nextOffset = lastPage.offset + lastPage.items.length;
        return nextOffset < lastPage.total ? nextOffset : undefined;
      },
      retry: false,
    };
  });
};

export const useClearAuditLogs = () => {
  const queryClient = useQueryClient();

  return createMutation(() => ({
    mutationFn: async (workspaceId?: string) => {
      const confirmed = await confirmAction(
        "Are you sure you want to permanently clear the audit log history? This action cannot be undone.",
        { title: "Clear Audit Logs", kind: "warning" },
      );
      if (!confirmed) throw new Error("Cancelled");

      return invokeWrapper<number>(
        "clear_audit_logs",
        { workspaceId: workspaceId ?? null },
        {
          errorMessage: "Failed to clear audit logs",
          shouldLogResult: false,
        },
      );
    },
    onSuccess: (deleted) => {
      toast.success(`Cleared ${deleted} audit log entries`);
      queryClient.invalidateQueries({ queryKey: AUDIT_LOG_QUERY_KEY });
    },
    onError: (err: Error) => {
      if (err.message === "Cancelled") return;
      toast.error(err.message || "Failed to clear audit logs");
    },
  }));
};
