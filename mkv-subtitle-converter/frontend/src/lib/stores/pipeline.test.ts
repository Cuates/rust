import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import type { RunSummary, SourceCounts } from '#lib/types/ipc.ts';
import {
  pipeline,
  resetPipeline,
  startPipelineTimer,
  stopPipelineTimer,
  handleFinished,
  handleCancelled,
  appendLog,
  flushLogs,
  handleStartedScanned,
  handleFileProcessed,
  handleFolderStatusUpdate
} from './pipeline.svelte';

describe('Pipeline Store Timer', () => {
  beforeEach(() => {
    resetPipeline();
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it('starts and ticks the pipeline timer correctly', () => {
    const startTime = Date.now();
    vi.setSystemTime(startTime);

    startPipelineTimer();

    // Advance timers by exactly 2500ms (2 seconds and 500ms)
    vi.advanceTimersByTime(2500);

    expect(pipeline.elapsedSeconds).toBe(2);
    expect(pipeline.elapsedMs).toBe(500);

    stopPipelineTimer();
  });

  it('stops the timer when explicitly requested', () => {
    const startTime = Date.now();
    vi.setSystemTime(startTime);
    startPipelineTimer();

    vi.advanceTimersByTime(1000);
    expect(pipeline.elapsedSeconds).toBe(1);

    stopPipelineTimer();

    vi.advanceTimersByTime(1000);
    expect(pipeline.elapsedSeconds).toBe(1);
  });

  it('clears existing timer if started twice', () => {
    const startTime = Date.now();
    vi.setSystemTime(startTime);
    startPipelineTimer();
    startPipelineTimer(); // Should hit `if (pipelineTimer) clearInterval(pipelineTimer);`

    vi.advanceTimersByTime(1000);
    expect(pipeline.elapsedSeconds).toBe(1);
    stopPipelineTimer();
  });

  it('stops the timer automatically on reset', () => {
    const startTime = Date.now();
    vi.setSystemTime(startTime);
    startPipelineTimer();
    vi.advanceTimersByTime(1000);

    resetPipeline();

    vi.advanceTimersByTime(1000);
    expect(pipeline.elapsedSeconds).toBe(0);
  });

  it('stops the timer automatically when finished', () => {
    const startTime = Date.now();
    vi.setSystemTime(startTime);
    startPipelineTimer();
    vi.advanceTimersByTime(1000);

    handleFinished({
      seconds: 1,
      milliseconds: 0,
      folderStatuses: {},
      succeededFiles: 1,
      failedFiles: 0,
      skippedFiles: 0,
      successFile: '',
      failureFile: ''
    });

    vi.advanceTimersByTime(1000);
    expect(pipeline.elapsedSeconds).toBe(1);
  });

  it('handles finished with missing fallback data', () => {
    // Pass empty object to trigger `?? 0` or `?? ''` fallbacks
    handleFinished({} as unknown as RunSummary);

    expect(pipeline.elapsedSeconds).toBe(0);
    expect(pipeline.elapsedMs).toBe(0);
    expect(pipeline.successReportDir).toBe('');
    expect(pipeline.failureReportDir).toBe('');
    expect(pipeline.filesSucceeded).toBe(0);
    expect(pipeline.filesFailed).toBe(0);
    expect(pipeline.filesSkipped).toBe(0);
    expect(pipeline.filesNoTracks).toBe(0);
  });

  it('stops the timer automatically when cancelled', () => {
    const startTime = Date.now();
    vi.setSystemTime(startTime);
    startPipelineTimer();
    vi.advanceTimersByTime(1000);

    handleCancelled();

    vi.advanceTimersByTime(1000);
    expect(pipeline.elapsedSeconds).toBe(1);
  });

  it('appends logs in batches and caps at 2000 lines', () => {
    vi.useFakeTimers();
    appendLog('Test log 1');
    // Buffered until the flush timer fires.
    expect(pipeline.logs.length).toBe(0);
    vi.advanceTimersByTime(150);
    expect(pipeline.logs).toEqual(['Test log 1']);

    for (let i = 0; i < 2001; i++) {
      appendLog(`Log ${i}`);
    }
    flushLogs();

    expect(pipeline.logs.length).toBe(2000);
    // "Test log 1" and "Log 0" were pushed out.
    expect(pipeline.logs[0]).toBe('Log 1');
    expect(pipeline.logs[1999]).toBe('Log 2000');
    expect(pipeline.logsDropped).toBe(2);
    vi.useRealTimers();
  });

  it('keeps only the newest lines of a single huge burst', () => {
    for (let i = 0; i < 5000; i++) appendLog(`L${i}`);
    flushLogs();
    expect(pipeline.logs.length).toBe(2000);
    expect(pipeline.logs[0]).toBe('L3000');
    expect(pipeline.logsDropped).toBe(3000);
  });

  it('flushes buffered lines when the run finishes', () => {
    appendLog('last line');
    handleFinished({});
    expect(pipeline.logs).toEqual(['last line']);
  });

  it('handles started scanned events', () => {
    handleStartedScanned(10);
    expect(pipeline.status).toBe('processing');
    expect(pipeline.totalFiles).toBe(10);
    expect(pipeline.folderCounts).toEqual({});

    handleStartedScanned(20, { '/test': 20 });
    expect(pipeline.totalFiles).toBe(20);
    expect(pipeline.folderCounts).toEqual({ '/test': 20 });
  });

  it('handles file processed events', () => {
    handleFileProcessed(1, 1);
    expect(pipeline.filesProcessed).toBe(1);
    expect(pipeline.tracksConverted).toBe(1);
    expect(pipeline.completedFilesPerDir).toEqual({});

    handleFileProcessed(2, 2, '/test');
    expect(pipeline.filesProcessed).toBe(2);
    expect(pipeline.completedFilesPerDir).toEqual({ '/test': 1 });

    handleFileProcessed(3, 3, '/test');
    expect(pipeline.completedFilesPerDir).toEqual({ '/test': 2 });
  });

  it('handles folder status updates', () => {
    handleFolderStatusUpdate('/test', 'processing');
    expect(pipeline.directoryStatuses).toEqual({ '/test': 'processing' });
  });
});

describe('pipeline store: run summary and sources', () => {
  const counts = (over: Partial<SourceCounts> = {}): SourceCounts => ({
    found: 0,
    succeeded: 0,
    failed: 0,
    skipped: 0,
    skippedExisting: 0,
    noTracks: 0,
    notStarted: 0,
    ...over
  });

  it('records MKV and SRT counts from the scan', () => {
    resetPipeline();
    handleStartedScanned(5, { '/a': 5 }, 3, 2);
    expect(pipeline.mkvFound).toBe(3);
    expect(pipeline.srtFound).toBe(2);
    resetPipeline();
    expect(pipeline.mkvFound).toBe(0);
    expect(pipeline.srtFound).toBe(0);
  });

  it('applies the typed run summary', () => {
    resetPipeline();
    handleFinished({
      seconds: 4,
      milliseconds: 250,
      successFile: '/ok',
      failureFile: '/bad',
      folderStatuses: { '/ok': 'done' },
      succeededFiles: 3,
      failedFiles: 1,
      skippedFiles: 2,
      skippedExisting: 4,
      noTracksFiles: 5,
      sourceDeleted: 2,
      cancelled: false,
      embedded: counts({ found: 3, succeeded: 1 }),
      loose: counts({ found: 4, succeeded: 2, skippedExisting: 2 })
    });
    expect(pipeline.status).toBe('done');
    expect(pipeline.filesSkippedExisting).toBe(4);
    expect(pipeline.sourcesDeleted).toBe(2);
    expect(pipeline.embeddedCounts.found).toBe(3);
    expect(pipeline.looseCounts.skippedExisting).toBe(2);
    expect(pipeline.directoryStatuses).toEqual({ '/ok': 'done' });
  });

  it('marks a cancelled summary as cancelled', () => {
    resetPipeline();
    handleFinished({ cancelled: true, notStartedFiles: 3 });
    expect(pipeline.status).toBe('cancelled');
  });

  it('counts a folder file once when only the final event carries the folder', () => {
    resetPipeline();
    // Two per-track events (no folder) and one final per-file event for a two-track MKV.
    handleFileProcessed(0, 1);
    handleFileProcessed(0, 2);
    handleFileProcessed(1, 2, '/movies');
    expect(pipeline.completedFilesPerDir).toEqual({ '/movies': 1 });
    expect(pipeline.tracksConverted).toBe(2);
  });
});
