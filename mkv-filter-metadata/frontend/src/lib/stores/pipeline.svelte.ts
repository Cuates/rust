import type { DirectoryStats } from '../types';
import { fileNameOf, formatDuration } from '../utils/formatters';

export const pipeline = $state({
  consoleLogs: [] as { id: number; text: string }[],
  processingActive: false,
  isAborting: false,
  resourceThrottled: false,
  lastRunSummary: null as {
    filesProcessed: number;
    timeFormatted: string;
    storageSavedPercent: number;
    originalBytes: number;
    outputBytes: number;
  } | null,
  historyClearTimestamp: 0,
  /** Bumped when a run ends so the queue refetches its folder statistics. */
  statsRefreshCount: 0,

  // Layout Metric Sync Parameters
  totalFilesCount: 0,
  completedFilesCount: 0,
  completedFilesPerDir: {} as Record<string, number>,
  /** Progress of each running file, keyed by the file's full path. */
  activeFiles: {} as Record<string, number>,
  /** The queue folder each running file belongs to, keyed by the file's full path. */
  activeFileRoots: {} as Record<string, string>,

  clearActiveFiles() {
    this.activeFiles = {};
    this.activeFileRoots = {};
  },

  /** True while at least one file of this queue folder has its sidecar running. */
  hasActiveFile(dir: string) {
    return Object.values<string>(this.activeFileRoots).includes(dir);
  },

  get overallProgress() {
    if (this.totalFilesCount === 0) return 0;
    let sumIntra = 0;
    for (const key in this.activeFiles) {
      sumIntra += this.activeFiles[key];
    }
    const completed = this.completedFilesCount;
    const fraction = completed + sumIntra / 100;
    const percent = (fraction / this.totalFilesCount) * 100;
    // Floor it so it doesn't say 100% until it's actually 100%
    return Math.floor(Math.min(100, Math.max(0, percent)));
  },

  get currentFileIndex() {
    return Math.min(
      this.totalFilesCount,
      this.completedFilesCount + Object.keys(this.activeFiles).length
    );
  },

  get totalScannedBytes() {
    let sum = 0;
    for (const dir in this.directoryStats) {
      sum += this.directoryStats[dir].total_size_bytes || 0;
    }
    return sum;
  },

  get activeTaskList() {
    return Object.entries<number>(this.activeFiles).map(([path, progress]) => ({
      path,
      filename: fileNameOf(path),
      progress
    }));
  },

  get currentFilename() {
    const keys = Object.keys(this.activeFiles);
    return keys.length > 0 ? fileNameOf(keys[keys.length - 1]) : '';
  },

  get intraFileProgress() {
    const keys = Object.keys(this.activeFiles);
    return keys.length > 0 ? this.activeFiles[keys[keys.length - 1]] || 0 : 0;
  },

  startTime: 0,
  runningTimeFormatted: '0ms',
  etaFormatted: '--',
  storageOriginalBytes: 0,
  storageOutputBytes: 0,

  // Granular Status tracking
  directoryStatuses: {} as Record<string, 'pending' | 'processing' | 'done' | 'error' | 'skipped'>,
  directoryErrors: {} as Record<string, boolean>,
  currentActiveDirectory: null as string | null,
  directoryStats: {} as Record<string, DirectoryStats>,
  hasProcessClicked: false
});

let timerInterval: ReturnType<typeof setInterval> | undefined = undefined;

export function startPipelineTimer() {
  if (timerInterval) clearInterval(timerInterval);
  pipeline.startTime = Date.now();

  timerInterval = setInterval(() => {
    const elapsedMs = Date.now() - pipeline.startTime;
    pipeline.runningTimeFormatted = formatDuration(elapsedMs);

    try {
      let sumIntra = 0;
      const vals = Object.values(pipeline.activeFiles);
      for (let i = 0; i < vals.length; i++) {
        sumIntra += vals[i] as number;
      }
      const completedFraction = pipeline.completedFilesCount + sumIntra / 100;

      if (
        pipeline.totalFilesCount > 0 &&
        completedFraction > 0.05 &&
        completedFraction < pipeline.totalFilesCount
      ) {
        const msPerFile = elapsedMs / completedFraction;
        const remainingFraction = pipeline.totalFilesCount - completedFraction;
        const remainingMs = remainingFraction * msPerFile;
        pipeline.etaFormatted = formatDuration(remainingMs);
      } else if (pipeline.totalFilesCount > 0 && completedFraction >= pipeline.totalFilesCount) {
        pipeline.etaFormatted = '0ms';
      } else {
        pipeline.etaFormatted = '--';
      }
    } catch (err) {
      console.error(LOG_MESSAGES.TIMER_TICK_ERROR, err);
    }
  }, 100);
}

export function stopPipelineTimer() {
  if (timerInterval) clearInterval(timerInterval);
}

import { invoke } from '@tauri-apps/api/core';
import { TAURI_COMMANDS, LOG_MESSAGES } from '../constants';

export async function emitLog(...logs: string[]) {
  for (const log of logs) {
    await invoke<void>(TAURI_COMMANDS.LOG_MESSAGE, { message: log });
  }
}

let logBuffer: { id: number; text: string }[] = [];
let flushTimeout: ReturnType<typeof setTimeout> | null = null;
let logIdCounter = 0;

export function addLogs(...logs: string[]) {
  for (const text of logs) {
    logBuffer.push({ id: logIdCounter++, text });
  }
  if (!flushTimeout) {
    flushTimeout = setTimeout(() => {
      pipeline.consoleLogs.push(...logBuffer);
      if (pipeline.consoleLogs.length > 1000) {
        const overflow = pipeline.consoleLogs.length - 1000;
        pipeline.consoleLogs.splice(0, overflow);
        pipeline.consoleLogs.unshift({
          id: logIdCounter++,
          text: LOG_MESSAGES.TRIMMED_ENTRIES(overflow)
        });
      }
      logBuffer = [];
      flushTimeout = null;
    }, 100);
  }
}
