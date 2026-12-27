import type { PipelineStatus } from '#lib/types.ts';
import type { RunSummary, SourceCounts } from '#lib/types/ipc.ts';

const emptyCounts = (): SourceCounts => ({
  found: 0,
  succeeded: 0,
  failed: 0,
  skipped: 0,
  skippedExisting: 0,
  noTracks: 0,
  notStarted: 0
});

interface PipelineState {
  status: PipelineStatus;
  totalFiles: number;
  mkvFound: number;
  srtFound: number;
  filesProcessed: number;
  tracksConverted: number;
  logs: string[];
  /** Lines already trimmed from the front of `logs`; keeps row keys stable. */
  logsDropped: number;
  elapsedSeconds: number;
  elapsedMs: number;
  successReportDir: string;
  failureReportDir: string;
  largeBatchWarning: boolean;
  directoryStatuses: Record<string, string>;
  folderCounts: Record<string, number>;
  completedFilesPerDir: Record<string, number>;
  filesSucceeded: number;
  filesFailed: number;
  filesSkipped: number;
  filesNoTracks: number;
  filesSkippedExisting: number;
  sourcesDeleted: number;
  embeddedCounts: SourceCounts;
  looseCounts: SourceCounts;
}

export const pipeline = $state<PipelineState>({
  status: 'idle',
  totalFiles: 0,
  mkvFound: 0,
  srtFound: 0,
  filesProcessed: 0,
  tracksConverted: 0,
  logs: [],
  logsDropped: 0,
  elapsedSeconds: 0,
  elapsedMs: 0,
  successReportDir: '',
  failureReportDir: '',
  largeBatchWarning: false,
  directoryStatuses: {},
  folderCounts: {},
  completedFilesPerDir: {},
  filesSucceeded: 0,
  filesFailed: 0,
  filesSkipped: 0,
  filesNoTracks: 0,
  filesSkippedExisting: 0,
  sourcesDeleted: 0,
  embeddedCounts: emptyCounts(),
  looseCounts: emptyCounts()
});

let pipelineTimer: ReturnType<typeof setInterval> | null = null;
let pipelineStartTime: number = 0;

export function startPipelineTimer(): void {
  if (pipelineTimer) clearInterval(pipelineTimer);
  pipelineStartTime = Date.now();
  pipelineTimer = setInterval(() => {
    const diff = Date.now() - pipelineStartTime;
    pipeline.elapsedSeconds = Math.floor(diff / 1000);
    pipeline.elapsedMs = diff % 1000;
  }, 100);
}

export function stopPipelineTimer(): void {
  if (pipelineTimer) {
    clearInterval(pipelineTimer);
    pipelineTimer = null;
  }
}

export function resetPipeline(): void {
  stopPipelineTimer();
  pipeline.status = 'idle';
  pipeline.totalFiles = 0;
  pipeline.mkvFound = 0;
  pipeline.srtFound = 0;
  pipeline.filesProcessed = 0;
  pipeline.tracksConverted = 0;
  clearLogs();
  pipeline.elapsedSeconds = 0;
  pipeline.elapsedMs = 0;
  pipeline.successReportDir = '';
  pipeline.failureReportDir = '';
  pipeline.largeBatchWarning = false;
  pipeline.directoryStatuses = {};
  pipeline.folderCounts = {};
  pipeline.completedFilesPerDir = {};
  pipeline.filesSucceeded = 0;
  pipeline.filesFailed = 0;
  pipeline.filesSkipped = 0;
  pipeline.filesNoTracks = 0;
  pipeline.filesSkippedExisting = 0;
  pipeline.sourcesDeleted = 0;
  pipeline.embeddedCounts = emptyCounts();
  pipeline.looseCounts = emptyCounts();
}

const MAX_LOG_LINES = 2000;
const LOG_FLUSH_MS = 100;

let pendingLogs: string[] = [];
let logFlushTimer: ReturnType<typeof setTimeout> | null = null;

/** Moves buffered log lines into the visible log in one update. */
export function flushLogs(): void {
  if (logFlushTimer) {
    clearTimeout(logFlushTimer);
    logFlushTimer = null;
  }
  if (pendingLogs.length === 0) return;
  const batch = pendingLogs;
  pendingLogs = [];
  // Only the newest MAX_LOG_LINES of the batch can ever stay visible.
  const incoming = batch.length > MAX_LOG_LINES ? batch.slice(-MAX_LOG_LINES) : batch;
  pipeline.logsDropped += batch.length - incoming.length;
  pipeline.logs.push(...incoming);
  const excess = pipeline.logs.length - MAX_LOG_LINES;
  if (excess > 0) {
    pipeline.logs.splice(0, excess);
    pipeline.logsDropped += excess;
  }
}

function clearLogs(): void {
  if (logFlushTimer) {
    clearTimeout(logFlushTimer);
    logFlushTimer = null;
  }
  pendingLogs = [];
  pipeline.logs = [];
  pipeline.logsDropped = 0;
}

/**
 * Queues a log line. Lines are applied in batches so a burst of backend output
 * causes one render instead of one per line. The log keeps the newest 2000 lines.
 */
export function appendLog(message: string): void {
  pendingLogs.push(message);
  if (!logFlushTimer) {
    logFlushTimer = setTimeout(flushLogs, LOG_FLUSH_MS);
  }
}

export function handleStartedScanned(
  total: number,
  folderCounts?: Record<string, number>,
  mkvCount = 0,
  srtCount = 0
): void {
  pipeline.status = 'processing';
  pipeline.totalFiles = total;
  pipeline.mkvFound = mkvCount;
  pipeline.srtFound = srtCount;
  if (folderCounts) {
    pipeline.folderCounts = folderCounts;
  }
}

export function handleFileProcessed(
  processed: number,
  converted: number,
  rootDir?: string | null
): void {
  pipeline.filesProcessed = processed;
  pipeline.tracksConverted = converted;
  if (rootDir) {
    pipeline.completedFilesPerDir[rootDir] = (pipeline.completedFilesPerDir[rootDir] || 0) + 1;
  }
}

/**
 * Applies the run summary returned by the backend. Missing fields fall back to zero so a
 * partial payload never breaks the UI.
 */
export function handleFinished(data: Partial<RunSummary>): void {
  stopPipelineTimer();
  flushLogs();
  pipeline.status = data.cancelled ? 'cancelled' : 'done';
  pipeline.elapsedSeconds = data.seconds ?? 0;
  pipeline.elapsedMs = data.milliseconds ?? 0;
  pipeline.successReportDir = data.successFile ?? '';
  pipeline.failureReportDir = data.failureFile ?? '';
  if (data.folderStatuses) {
    pipeline.directoryStatuses = data.folderStatuses;
  }
  pipeline.filesSucceeded = data.succeededFiles ?? 0;
  pipeline.filesFailed = data.failedFiles ?? 0;
  pipeline.filesSkipped = data.skippedFiles ?? 0;
  pipeline.filesNoTracks = data.noTracksFiles ?? 0;
  pipeline.filesSkippedExisting = data.skippedExisting ?? 0;
  pipeline.sourcesDeleted = data.sourceDeleted ?? 0;
  pipeline.embeddedCounts = data.embedded ?? emptyCounts();
  pipeline.looseCounts = data.loose ?? emptyCounts();
}

export function handleCancelled(): void {
  stopPipelineTimer();
  flushLogs();
  pipeline.status = 'cancelled';
}

export function handleFolderStatusUpdate(folder: string, status: string): void {
  pipeline.directoryStatuses[folder] = status;
}
