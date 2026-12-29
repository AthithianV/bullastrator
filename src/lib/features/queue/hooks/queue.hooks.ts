import { createMutation, createQuery, useQueryClient } from "@tanstack/svelte-query";
import { confirm } from "@tauri-apps/plugin-dialog";
import { useRefetchJobsinQueue } from "job/hooks/job.hooks.svelte";
import { useQueueState } from "queue/store/queueContext.svelte";
import { queueStore } from "queue/store/queueStore.svelte";
import { invokeWrapper } from "shared/helpers/invokeWrapper";
import type {
  ConnectionWithQueue,
  QueueDetails,
  QueueMetrics,
  QueueWorker,
  ReadQueueModel,
} from "../interface/queue.types";
import { confirmAction } from "$lib/shared/helpers/confirmAction";
import { tabStore } from "tabs/store/tabStore.svelte";
import { useCreateTab, useDeleteTab } from "tabs/hooks/tab.hooks";
import { FOLDER_QUERY_KEY } from "folder/hooks/folder.hooks.svelte";

// Define the unique key for the connections list
export const QUEUE_QUERY_KEY = ["queue"];

// --- QUERY HOOKS (READ) ---

/**
 * 🎣 Hook to store all queue names in a connection.
 * Calls the Rust command `sync_all_queue_names`.
 */
export const useSyncAllQueues = () => {
  const queryClient = useQueryClient();
  const { mutate: createTab } = useCreateTab();

  return createMutation(() => ({
    mutationFn: async (connectionId: string) =>
      invokeWrapper<void>(
        "sync_all_queue_names",
        { connectionId },
        {
          errorMessage: "Failed to sync queues, Check Connection",
          successMessage: "Queues synced successfully",
          shouldToast: true,
        },
      ),
    onMutate: (connectionId: string) => {
      queueStore.isSyncing = true;
      queueStore.connectionOnSync = connectionId;
      createTab({
        id: connectionId,
        title: "All Queues",
        connectionId,
        params: {
          type: "FOLDER",
          folderId: connectionId,
          folderName: "All Queues",
          connectionId,
        },
      });
    },
    onSettled: (_data, _error, connectionId) => {
      queueStore.isSyncing = false;
      queueStore.connectionOnSync = null;
      queryClient.invalidateQueries({
        queryKey: [...QUEUE_QUERY_KEY, "ACTIVE_WORKSPACE"],
      });
      queryClient.invalidateQueries({
        queryKey: ["connections"],
      });
      queryClient.invalidateQueries({
        queryKey: [...FOLDER_QUERY_KEY, "list", connectionId],
      });
      queryClient.invalidateQueries({
        queryKey: [...FOLDER_QUERY_KEY, "queues", connectionId],
      });
    },
    retry: false,
  }));
};

/**
 * 🎣 Hook to pause a queue in a connection.
 * Calls the Rust command `pause_queue`.
 */
export const usePauseQueue = () => {
  const queueState = useQueueState();
  const refetchJobs = useRefetchJobsinQueue();

  return createMutation(() => ({
    mutationFn: async (shouldPause: boolean) => {
      const confirmation = await confirmAction(
        `Are you should want to ${
          shouldPause ? "pause" : "resume"
        } this queue: ${queueState.queueName}`,
        { title: "Pause / Resume Queue", kind: "warning" },
      );

      if (!confirmation) throw new Error("Cancelled");

      return invokeWrapper<void>(
        "pause_queue",
        {
          connectionId: queueState.connectionId,
          queueName: queueState.queueName,
          shouldPause,
        },
        {
          errorMessage: "Failed to pause queues, Check Connection",
          successMessage: `Queues ${shouldPause ? "paused" : "resumed"} successfully`,
          shouldToast: true,
        },
      );
    },
    onSuccess: () => {
      refetchJobs();
    },
    retry: false,
  }));
};

/**
 * 🎣 Hook to permanently obliterate a queue and all of its jobs/metadata.
 * Calls the Rust command `obliterate_queue`.
 */
export const useObliterateQueue = () => {
  const queueState = useQueueState();
  const queryClient = useQueryClient();
  const { mutateAsync: closeTab } = useDeleteTab();

  return createMutation(() => ({
    mutationFn: async (force: boolean) =>
      invokeWrapper<string>(
        "obliterate_queue",
        {
          connectionId: queueState.connectionId,
          queueName: queueState.queueName,
          force,
        },
        {
          errorMessage: "Failed to obliterate queue",
          successMessage: `Queue "${queueState.queueName}" obliterated`,
          shouldToast: true,
        },
      ),
    onSuccess: async () => {
      const connectionId = queueState.connectionId;
      await Promise.all([
        queryClient.invalidateQueries({
          queryKey: [...QUEUE_QUERY_KEY, "ACTIVE_WORKSPACE"],
        }),
        queryClient.invalidateQueries({
          queryKey: ["connections"],
        }),
        queryClient.invalidateQueries({
          queryKey: [...FOLDER_QUERY_KEY, "list", connectionId],
        }),
        queryClient.invalidateQueries({
          queryKey: [...FOLDER_QUERY_KEY, "queues", connectionId],
        }),
      ]);
      if (queueState.tabId) {
        await closeTab(queueState.tabId);
      }
    },
    retry: false,
  }));
};

/**
 * 🎣 Hook to fetch a queue details.
 * Calls the Rust command `get_queue_details`.
 * @param connection_id The ID of the connection to fetch.
 */
export const useGetQueuesDetails = () => {
  const queueState = useQueueState();

  return createQuery(() => ({
    queryKey: [
      ...QUEUE_QUERY_KEY,
      "QUEUE_DETAILS",
      queueState.connectionId,
      queueState.queueName,
      queueState.tabId,
    ],
    queryFn: () =>
      invokeWrapper<QueueDetails | null>("get_queue_details", {
        connectionId: queueState.connectionId,
        queueName: queueState.queueName,
      }),
    enabled:
      !!queueState.connectionId &&
      !!queueState.queueName &&
      tabStore.activeTab === queueState.tabId,
  }));
};

/**
 * 🎣 Hook to fetch active workers connected to the current queue.
 * Calls the Rust command `get_queue_workers`.
 */
export const useGetQueueWorkers = (isEnabled: () => boolean = () => false) => {
  const queueState = useQueueState();

  return createQuery(() => ({
    queryKey: [
      ...QUEUE_QUERY_KEY,
      "QUEUE_WORKERS",
      queueState.connectionId,
      queueState.queueName,
      queueState.tabId,
    ],
    queryFn: () =>
      invokeWrapper<QueueWorker[]>(
        "get_queue_workers",
        {
          connectionId: queueState.connectionId,
          queueName: queueState.queueName,
        },
        {
          shouldToast: false,
          errorMessage: "Failed to fetch queue workers",
          shouldLogResult: false,
        },
      ),
    enabled:
      isEnabled() &&
      !!queueState.connectionId &&
      !!queueState.queueName &&
      tabStore.activeTab === queueState.tabId,
    retry: false,
    refetchInterval: isEnabled() ? 5000 : false,
  }));
};

/**
 * 🎣 Hook to fetch queue throughput and latency metrics.
 * Calls the Rust command `get_queue_metrics`.
 */
export const useGetQueueMetrics = (
  isEnabled: () => boolean = () => false,
  rangeMinutes: () => number = () => 60,
) => {
  const queueState = useQueueState();

  return createQuery(() => {
    const range = rangeMinutes();
    return {
      queryKey: [
        ...QUEUE_QUERY_KEY,
        "QUEUE_METRICS",
        queueState.connectionId,
        queueState.queueName,
        queueState.tabId,
        range,
      ],
      queryFn: () =>
        invokeWrapper<QueueMetrics>(
          "get_queue_metrics",
          {
            connectionId: queueState.connectionId,
            queueName: queueState.queueName,
            rangeMinutes: range,
          },
          {
            shouldToast: false,
            errorMessage: "Failed to fetch queue metrics",
            shouldLogResult: false,
          },
        ),
      enabled:
        isEnabled() &&
        !!queueState.connectionId &&
        !!queueState.queueName &&
        tabStore.activeTab === queueState.tabId,
      retry: false,
      refetchInterval: isEnabled() ? 10_000 : false,
    };
  });
};

/**
 * 🎣 Hook to select all queues for one connection from the active-workspace cache.
 * @param connectionId The ID of the connection to select.
 */
export const useGetAllQueuesByConnection = (
  connectionId: string | (() => string),
) => {
  return createQuery(() => ({
    // Reuse the active-workspace query instead of making a second request
    // for the same queue data.
    queryKey: [...QUEUE_QUERY_KEY, "ACTIVE_WORKSPACE", queueStore.isSyncing],
    queryFn: () => invokeWrapper<ConnectionWithQueue[]>("get_all_queues_by_workspace"),
    select: (connections) =>
      connections.find(
        (connection) =>
          connection.id ===
          (typeof connectionId === "function" ? connectionId() : connectionId),
      )?.queues ?? [],
    enabled: !!(typeof connectionId === "function" ? connectionId() : connectionId),
    refetchInterval: false,
    placeholderData: (previousData) => previousData,
  }));
};

/**
 * 🎣 Hook to fetch all queues of the active workspace.
 */
export const useGetAllQueues = () => {
  return createQuery(() => ({
    queryKey: [...QUEUE_QUERY_KEY, "ACTIVE_WORKSPACE", queueStore.isSyncing],
    queryFn: () => invokeWrapper<ConnectionWithQueue[]>("get_all_queues_by_workspace"),
    refetchInterval: (query) =>
      queueStore.isSyncing || query.state.data?.some((conn) => conn.isSyncing)
        ? 2000
        : false,
    placeholderData: (previousData) => previousData,
    staleTime: 0,
  }));
};
