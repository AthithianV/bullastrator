import type {
  JobDetails,
  JobSearchResult,
  JobStatus,
  QueueJobCounts,
} from "job/interface/job.types";
import type {
  AddJobPayload,
  DeleteJobsPayload,
  GetJobsPayload,
  JobFilterType,
  PromoteJobsPayload,
  RetryJobPayload,
  UpdateJobPayload,
} from "job/interface/jobPayload.types";
import { tabStore } from "tabs/store/tabStore.svelte";

import {
  createInfiniteQuery,
  createMutation,
  createQuery,
  useQueryClient,
} from "@tanstack/svelte-query";
import { QUEUE_QUERY_KEY } from "queue/hooks/queue.hooks";
import { useQueueState } from "queue/store/queueContext.svelte";
import { invokeWrapper } from "shared/helpers/invokeWrapper";
import { useDebounce } from "shared/hooks/useDebounce.svelte";
import { toast } from "svelte-sonner";
import { confirmAction } from "shared/helpers/confirmAction";

export const JOB_QUERY_KEY = ["jobs"];

export const useGetJobById = () => {
  const queueState = useQueueState();

  const getDebouncedJobId = useDebounce(
    () => queueState.active.selectedJob,
    500,
  );

  return createQuery(() => {
    const debouncedId = getDebouncedJobId();

    const payload = {
      queueName: queueState.queueName,
      connectionId: queueState.connectionId,
      jobId: debouncedId,
      status: queueState.currentStatus,
    };

    const isEnabled =
      !!debouncedId &&
      !!queueState.queueName &&
      !!queueState.connectionId &&
      !!queueState.currentStatus &&
      tabStore.activeTab === queueState.tabId;

    return {
      queryKey: [
        ...JOB_QUERY_KEY,
        "JOB_BY_ID",
        queueState.connectionId,
        queueState.queueName,
        debouncedId,
        queueState.currentStatus,
        queueState.tabId,
      ],
      queryFn: () =>
        invokeWrapper<JobDetails>(
          "get_jobs_by_id",
          { ...payload },
          {
            shouldToast: false,
            errorMessage: "Failed to fetch job with Id " + debouncedId,
            shouldLogResult: false,
          },
        ),
      retry: false,
      enabled: isEnabled,
    };
  });
};

export const EXPORT_JOB_DATA_PAGE_SIZE = 100;

export const useGetJobData = (
  isEnabled: () => boolean = () => false,
  includeFailedReason: () => boolean = () => false,
) => {
  const queueState = useQueueState();

  return createInfiniteQuery<unknown[], Error>(() => {
    const selectedJobIds = [...queueState.active.selectedJobIds];
    const isSelectionMode = selectedJobIds.length > 0;
    const selectionKey = isSelectionMode ? [...selectedJobIds].sort().join(",") : "ALL";
    const totalCount = queueState.jobCounts[queueState.currentStatus] ?? 0;
    const withFailedReason = includeFailedReason();

    return {
      queryKey: [
        ...JOB_QUERY_KEY,
        "JOB_DATA",
        queueState.connectionId,
        queueState.queueName,
        queueState.currentStatus,
        queueState.tabId,
        selectionKey,
        withFailedReason,
      ],
      initialPageParam: 0,
      queryFn: ({ pageParam }) => {
        const start = Number(pageParam) || 0;
        const payload = isSelectionMode
          ? {
              queueName: queueState.queueName,
              connectionId: queueState.connectionId,
              jobIds: selectedJobIds,
              status: queueState.currentStatus,
              includeFailedReason: withFailedReason,
            }
          : {
              queueName: queueState.queueName,
              connectionId: queueState.connectionId,
              jobIds: [],
              status: queueState.currentStatus,
              start,
              end: start + EXPORT_JOB_DATA_PAGE_SIZE - 1,
              includeFailedReason: withFailedReason,
            };

        return invokeWrapper<unknown[]>(
          "get_jobs_data",
          { ...payload },
          {
            shouldToast: false,
            errorMessage: "Failed to fetch job data",
            shouldLogResult: false,
          },
        );
      },
      getNextPageParam: (lastPage, _allPages, lastPageParam) => {
        if (isSelectionMode || lastPage.length === 0) return undefined;
        const nextStart = (Number(lastPageParam) || 0) + EXPORT_JOB_DATA_PAGE_SIZE;
        if (totalCount > 0) {
          return nextStart < totalCount ? nextStart : undefined;
        }
        return lastPage.length >= EXPORT_JOB_DATA_PAGE_SIZE ? nextStart : undefined;
      },
      retry: false,
      enabled: isEnabled() && !!queueState.queueName && !!queueState.connectionId,
    };
  });
};

export const useGetJobLog = () => {
  const queueState = useQueueState();
  const getDebouncedJobId = useDebounce(
    () => queueState.active.selectedJob,
    500,
  );

  return createQuery(() => {
    const jobId = getDebouncedJobId();

    const payload = {
      queueName: queueState.queueName,
      connectionId: queueState.connectionId,
      jobId,
      status: queueState.currentStatus,
    };

    const isEnabled =
      !!jobId &&
      !!queueState.queueName &&
      !!queueState.connectionId &&
      !!queueState.currentStatus &&
      tabStore.activeTab === queueState.tabId;

    return {
      queryKey: [
        ...JOB_QUERY_KEY,
        "JOB_LOGS",
        queueState.connectionId,
        queueState.queueName,
        jobId,
        queueState.currentStatus,
        queueState.tabId,
      ],
      queryFn: () =>
        invokeWrapper<string[]>(
          "get_job_logs",
          { ...payload },
          {
            shouldToast: false,
            errorMessage: "Failed to fetch job with Id " + jobId,
            shouldLogResult: false,
          },
        ),
      retry: false,
      enabled: isEnabled,
    };
  });
};

export const useGetJobCountInQueue = () => {
  const queueState = useQueueState();

  return createQuery(() => {
    return {
      queryKey: ["JOB_COUNT", queueState.queueName, queueState.tabId, queueState.connectionId],
      queryFn: async () =>
        invokeWrapper<QueueJobCounts[]>(
          "get_job_count_in_queue",
          {
            queueName: queueState.queueName,
            connectionId: queueState.connectionId,
          },
          {
            shouldToast: false,
          },
        ),
      staleTime: 5 * 1000,
      enabled:
        !!queueState.queueName &&
        !!queueState.connectionId &&
        tabStore.activeTab === queueState.tabId,
    };
  });
};

export const useAddJob = () => {
  const queueState = useQueueState();
  const refetchJobs = useRefetchJobsinQueue();

  return createMutation(() => ({
    mutationFn: async (jobs: AddJobPayload[]) => {
      return invokeWrapper<string[]>(
        "add_job_to_queue",
        {
          jobs,
          connectionId: queueState.connectionId,
          queueName: queueState.queueName,
        },
        {
          shouldToast: true,
          successMessage: "Jobs added successfully",
          errorMessage: "Failed to add jobs",
          shouldLogResult: true,
        },
      );
    },
    onSuccess: async () => {
      await refetchJobs();
    },
    onMutate: () => {
      queueState.actionInProgress = "ADD";
    },
    onSettled: () => {
      queueState.actionInProgress = null;
    },
  }));
};

export type BulkJobMode = "selected" | "filtered" | "all";

function formatFilterSummary(filters: JobFilterType[]): string {
  return filters
    .map((f) => {
      const value = Array.isArray(f.value)
        ? f.value.join(" - ")
        : String(f.value);
      return `${f.type}: "${value}"`;
    })
    .join(", ");
}

export const usePromoteJobs = () => {
  const refetchJobs = useRefetchJobsinQueue();
  const queueState = useQueueState();

  return createMutation(() => ({
    mutationFn: async (mode: BulkJobMode = "selected") => {
      const payload: PromoteJobsPayload = {
        queueName: queueState.queueName,
        connectionId: queueState.connectionId,
      };

      let message: string;
      let typedConfirm: string | undefined;
      if (mode === "filtered") {
        if (queueState.searchFilters.length === 0) {
          throw new Error("Apply at least one filter before promoting filtered jobs");
        }
        message = `This action cannot be reverted. Are you sure you want to promote all delayed jobs matching (${formatFilterSummary(queueState.searchFilters)})?`;
        typedConfirm = "PROMOTE FILTERED";
      } else {
        const count =
          mode === "all"
            ? queueState.jobCounts.delayed
            : queueState.active.selectedJobIds.length;
        message = `This action cannot be reverted. Are you sure want to promote ${mode === "all" ? "all" : "selected"} (${count}) jobs? `;
      }

      const confirmation = await confirmAction(
        message,
        { title: "Promote", kind: "warning" },
        typedConfirm,
      );

      if (!confirmation) throw new Error("Cancelled");

      queueState.actionInProgress = "PROMOTE";
      try {
        if (mode === "all") {
          return await invokeWrapper<string>("promote_all_jobs", { ...payload });
        }
        if (mode === "filtered") {
          return await invokeWrapper<string>("promote_filtered_jobs", {
            ...payload,
            filters: queueState.searchFilters,
          });
        }

        return await invokeWrapper<string[]>("promote_jobs", {
          ...payload,
          jobIds: queueState.active.selectedJobIds,
        });
      } catch (e: any) {
        console.error(e);
        throw e;
      }
    },
    onSuccess: async (result) => {
      toast.success(
        typeof result === "string" ? result : "Jobs promoted successfully",
      );
      queueState.active.selectedJobIds = [];
      queueState.active.selectedJob = null;
      queueState.active.jobViewSize = 0;

      await refetchJobs();
    },
    onError: (err: any) => {
      if (err.message === "Cancelled") return;
      toast.error(err.message || "Failed to promote jobs");
    },
    onSettled: () => {
      queueState.actionInProgress = null;
    },
  }));
};

export const useDeleteJobs = () => {
  const queueState = useQueueState();
  const refetchJobs = useRefetchJobsinQueue();

  return createMutation(() => ({
    mutationFn: async (mode: BulkJobMode) => {
      let payload: DeleteJobsPayload = {
        queueName: queueState.queueName,
        connectionId: queueState.connectionId,
        status: queueState.currentStatus,
      };

      let message: string;
      let typedConfirm: string | undefined;
      if (mode === "filtered") {
        if (queueState.searchFilters.length === 0) {
          throw new Error("Apply at least one filter before deleting filtered jobs");
        }
        message = `This action cannot be reverted. Are you sure you want to delete all ${queueState.currentStatus} jobs matching (${formatFilterSummary(queueState.searchFilters)})?`;
        typedConfirm = "DELETE FILTERED";
      } else {
        const count =
          mode === "all"
            ? queueState.jobCounts[queueState.currentStatus]
            : queueState.active.selectedJobIds.length;
        message = `This action cannot be reverted. Are you sure want to delete ${mode === "all" ? "all" : "selected"} (${count}) jobs? `;
        typedConfirm = mode === "all" ? `DELETE ALL ${count} JOBS` : undefined;
      }

      const confirmation = await confirmAction(
        message,
        { title: "Delete job(s)", kind: "warning" },
        typedConfirm,
      );

      if (!confirmation) throw new Error("Cancelled");

      queueState.actionInProgress = "DELETE";
      try {
        if (mode === "all") {
          return await invokeWrapper<string>("delete_all_jobs", {
            ...payload,
            removeChildren: false,
          });
        }
        if (mode === "filtered") {
          return await invokeWrapper<string>("delete_filtered_jobs", {
            ...payload,
            filters: queueState.searchFilters,
            removeChildren: false,
          });
        }
        return await invokeWrapper<string[]>("delete_jobs", {
          ...payload,
          jobIds: queueState.active.selectedJobIds,
        });
      } catch (e: any) {
        console.error(e);
        throw e;
      }
    },
    onSuccess: async (result) => {
      toast.success(
        typeof result === "string" ? result : "Jobs deleted successfully",
      );
      queueState.active.selectedJobIds = [];
      queueState.active.selectedJob = null;
      queueState.active.jobViewSize = 0;
      await refetchJobs();
    },
    onError: (err: any) => {
      if (err.message === "Cancelled") return;
      toast.error(err.message || "Failed to delete jobs");
    },
    onSettled: () => {
      queueState.actionInProgress = null;
    },
  }));
};

export const useGetJobsInQueues = () => {
  const queueState = useQueueState();

  return createInfiniteQuery<JobSearchResult, Error>(() => {
    const payload: GetJobsPayload = {
      queueName: queueState.queueName,
      status: queueState.currentStatus,
      limit: queueState.itemsPerPage,
      connectionId: queueState.connectionId,
      filters: queueState.searchFilters,
    };

    return {
      queryKey: [
        "get_jobs",
        queueState.connectionId,
        queueState.queueName,
        queueState.currentStatus,
        queueState.tabId,
        JSON.stringify(queueState.searchFilters),
      ],
      initialPageParam: 0,
      queryFn: ({ pageParam, signal }) => {
        if (signal.aborted) throw new Error("Fetch aborted by user");
        return invokeWrapper<JobSearchResult>(
          "get_jobs_in_queue",
          { ...payload, cursor: pageParam },
          {
            shouldToast: false,
            errorMessage: "Failed to search jobs",
          },
        );
      },
      getNextPageParam: (lastPage) => {
        // Only return the next cursor if the backend says there's more.
        // If hasMore is 0, returning null stops the infinite loop.
        return lastPage.hasMore > 0 ? lastPage.nextCursor : null;
      },
      enabled: tabStore.activeTab === queueState.tabId,
      staleTime: 5 * 1000,
      placeholderData: (previousData) => previousData,
    };
  });
};

export const useAbortJobsFetch = () => {
  const queryClient = useQueryClient();
  const queueState = useQueueState();

  return async () => {
    await queryClient.cancelQueries({
      queryKey: [
        "get_jobs",
        queueState.connectionId,
        queueState.queueName,
        queueState.currentStatus,
        queueState.tabId,
        JSON.stringify(queueState.searchFilters),
      ],
    });
  };
};

export const useRefetchJobsinQueue = () => {
  const queryClient = useQueryClient();
  const queueState = useQueueState();

  return async () => {
    await queryClient.resetQueries({
      queryKey: ["get_jobs", queueState.connectionId, queueState.queueName],
    });

    queryClient.invalidateQueries({
      queryKey: [
        ...QUEUE_QUERY_KEY,
        "QUEUE_DETAILS",
        queueState.connectionId,
        queueState.queueName,
        queueState.tabId,
      ],
    });

    await queryClient.invalidateQueries({
      queryKey: ["JOB_COUNT", queueState.queueName, queueState.tabId, queueState.connectionId],
    });
  };
};

export const useUpdateJobData = () => {
  const queryClient = useQueryClient();

  const queueState = useQueueState();

  return createMutation(() => ({
    mutationFn: async (payload: UpdateJobPayload) => {
      try {
        const result = await invokeWrapper("update_job_data", {
          ...payload,
          connectionId: queueState.connectionId,
          queueName: queueState.queueName,
        });
        return { result, payload };
      } catch (e: any) {
        console.error(e);
        throw e;
      }
    },
    onSuccess: ({ result, payload: updatedJobPayload }) => {
      toast.success("Job updated successfully");
      queryClient.invalidateQueries({
        queryKey: [...JOB_QUERY_KEY, "JOB_BY_ID", queueState.queueName, updatedJobPayload.jobId],
      });
    },
    onError: (err: any) => {
      console.error(err);
      toast.error(err.message || "Failed to update job");
    },
    onMutate: () => {
      queueState.actionInProgress = "UPDATE";
    },
    onSettled: () => {
      queueState.actionInProgress = null;
    },
  }));
};

export const useRetryJob = () => {
  const refetchJobs = useRefetchJobsinQueue();
  const queueState = useQueueState();

  return createMutation(() => ({
    mutationFn: async ({
      mode,
      retryJobStatus,
    }: {
      mode: BulkJobMode;
      retryJobStatus: JobStatus;
    }) => {
      const payload: RetryJobPayload = {
        queueName: queueState.queueName,
        connectionId: queueState.connectionId,
        retryJobStatus: retryJobStatus === "completed" ? "completed" : "failed",
      };

      let message: string;
      let typedConfirm: string | undefined;
      if (mode === "filtered") {
        if (queueState.searchFilters.length === 0) {
          throw new Error("Apply at least one filter before retrying filtered jobs");
        }
        message = `This action cannot be reverted. Are you sure you want to retry all ${payload.retryJobStatus} jobs matching (${formatFilterSummary(queueState.searchFilters)})?`;
        typedConfirm = "RETRY FILTERED";
      } else {
        const count =
          mode === "all"
            ? queueState.jobCounts[queueState.currentStatus]
            : queueState.active.selectedJobIds.length;
        message = `This action cannot be reverted. Are you sure want to retry ${mode === "all" ? "all" : "selected"} (${count}) jobs? `;
        typedConfirm = mode === "all" ? `RETRY ALL ${count} JOBS` : undefined;
      }

      const confirmation = await confirmAction(
        message,
        { title: "Retry", kind: "warning" },
        typedConfirm,
      );

      if (!confirmation) throw new Error("Cancelled");

      queueState.actionInProgress = "RETRY";

      try {
        if (mode === "all") {
          return await invokeWrapper<string>("retry_all_failed_jobs", { ...payload });
        }
        if (mode === "filtered") {
          return await invokeWrapper<string>("retry_filtered_jobs", {
            ...payload,
            filters: queueState.searchFilters,
          });
        }
        return await invokeWrapper<string[]>(
          "retry_failed_jobs",
          {
            ...payload,
            jobIds: queueState.active.selectedJobIds,
          },
          { shouldLogResult: true },
        );
      } catch (e: any) {
        throw e;
      }
    },
    onSuccess: async (result) => {
      toast.success(
        typeof result === "string" ? result : "Job(s) retried successfully",
      );
      queueState.active.selectedJobIds = [];
      queueState.active.selectedJob = null;
      queueState.active.jobViewSize = 0;
      await refetchJobs();
    },
    onError: (err: any) => {
      if (err.message === "Cancelled") return;
      console.error(err);
      toast.error(err.message || "Failed to retry job");
    },
    onSettled: () => {
      queueState.actionInProgress = null;
    },
  }));
};
