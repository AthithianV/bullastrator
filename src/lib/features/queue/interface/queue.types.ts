import type { Job, JobDetailsTab, JobStatus, QueueJobCounts } from "job/interface/job.types";
import type { JobFilterType } from "job/interface/jobPayload.types";

export interface ConnectionWithQueue {
  id: string;
  name: string;
  color: string;
  isSyncing?: boolean;
  role?: "ADMIN" | "EDITOR" | "VIEWER";
  folderScope?: "SELECTED" | "ALL";
  queueScope?: "SELECTED" | "ALL";
  queues: ReadQueueModel[];
}

export interface ReadQueueModel {
  id: string;
  connectionId: string;
  queueName: string;
  role?: "ADMIN" | "EDITOR" | "VIEWER";
}

export interface CreateQueueModel {
  connectionId: string;
  queueName: string;
  displayName: string | null;
  isStarred: boolean | null;
  autoRefreshRate: number | null;
  notificationSettings: string | null;
}

export interface UpdateQueueModel {
  displayName?: string;
  isStarred?: boolean;
  autoRefreshRate?: number;
  notificationSettings?: string;
}

export type QueueAction =
  | "add"
  | "add-multiple"
  | "import-jobs"
  | "export-jobs"
  | "retry-failed"
  | "promote-delayed"
  | "delete"
  | "filter"
  | "refresh"
  | "clear"
  | "search";

export interface QueueActionItem {
  actionName: QueueAction;
  description: string;
  onClick?: () => void;
  visibleOnlyFor?: JobStatus;
  size?: "default" | "sm" | "lg" | "icon";
  className?: string;
}

export interface QueueStatusTabState {
  selectedJob?: string | null;
  jobDetailsTab?: JobDetailsTab | null;
  jobViewSize?: number;
}

export interface QueueTabParams {
  type?: "QUEUE";
  connectionId: string;
  queueName: string;
  searchFilters?: JobFilterType[];
  state?: JobStatus;
  statusStates?: Partial<Record<JobStatus, QueueStatusTabState>>;
}

export interface QueueDetails {
  name: string;
  isPaused: boolean;
  version: string;
  prefix: string;
  activeWorkers?: number;
  role?: "ADMIN" | "EDITOR" | "VIEWER";
}

export interface QueueWorker {
  id: string;
  addr: string;
  ip: string;
  port: string;
  ageSecs: number;
  idleSecs: number;
  cmd: string;
  flags: string;
  db: number;
  rawName: string;
  workerName?: string | null;
}

export interface MetricSeries {
  totalCount: number;
  availablePoints: number;
  prevTs: number;
  prevCount: number;
  data: number[];
  windowTotal: number;
  avgPerMin: number;
  peakPerMin: number;
}

export interface TimingStats {
  sampleCount: number;
  avgMs: number;
  minMs: number;
  p50Ms: number;
  p95Ms: number;
  maxMs: number;
}

export interface JobTimingPoint {
  id: string;
  status: "completed" | "failed";
  finishedOn: number;
  responseMs: number;
  processMs: number;
}

export interface QueueMetrics {
  queueName: string;
  rangeMinutes: number;
  metricsEnabled: boolean;
  completed: MetricSeries;
  failed: MetricSeries;
  errorRatePct: number;
  responseTime: TimingStats;
  processTime: TimingStats;
  recentTimings: JobTimingPoint[];
}

export interface ReadQueueWithCounts extends ReadQueueModel {
  counts: QueueJobCounts;
  details: QueueDetails;
}
