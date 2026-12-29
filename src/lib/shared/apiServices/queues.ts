import { id, type WebCommand } from ".";

export const QUEUE_ROUTES: Record<string, WebCommand> = {
  sync_all_queue_names: {
    method: "GET",
    path: (args) => `/queues/sync/${id(args.connectionId, "connectionId")}`,
  },
  get_queue_details: {
    method: "GET",
    path: (args) =>
      `/queues/${id(args.connectionId, "connectionId")}/${id(args.queueName, "queueName")}`,
  },
  get_queue_workers: {
    method: "GET",
    path: (args) =>
      `/queues/${id(args.connectionId, "connectionId")}/${id(args.queueName, "queueName")}/workers`,
  },
  get_queue_metrics: {
    method: "GET",
    path: (args) =>
      `/queues/${id(args.connectionId, "connectionId")}/${id(args.queueName, "queueName")}/metrics`,
    query: (args) => ({
      range: args.rangeMinutes ?? 60,
    }),
  },
  pause_queue: {
    method: "POST",
    path: (args) =>
      `/queues/${id(args.connectionId, "connectionId")}/${id(args.queueName, "queueName")}/pause`,
    body: (args) => ({ paused: args.shouldPause }),
  },
  obliterate_queue: {
    method: "POST",
    path: (args) =>
      `/queues/${id(args.connectionId, "connectionId")}/${id(args.queueName, "queueName")}/obliterate`,
    body: (args) => ({ force: Boolean(args.force) }),
  },
};
