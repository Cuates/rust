import { describe, it, expect } from 'vitest';
import {
  CollisionPolicySchema,
  ConversionModeSchema,
  DirectoryStatsSchema,
  FailedFileSchema,
  FileStatSchema,
  FolderReportStatusSchema,
  IpcPayloadDataSchema,
  RunSummarySchema,
  SourceCountsSchema,
  SourceKindSchema,
  SubtitleMetadataSchema
} from './ipc';

// These fixtures are written the way the Rust side serialises them (camelCase, explicit nulls).
const counts = {
  found: 4,
  succeeded: 2,
  failed: 0,
  skipped: 1,
  skippedExisting: 1,
  noTracks: 0,
  notStarted: 0
};

describe('IPC schemas', () => {
  it('accepts every conversion option and rejects unknown ones', () => {
    for (const m of ['embedded', 'loose', 'both']) {
      expect(ConversionModeSchema.safeParse(m).success).toBe(true);
    }
    for (const p of ['skip', 'overwrite', 'keepBoth']) {
      expect(CollisionPolicySchema.safeParse(p).success).toBe(true);
    }
    for (const k of ['embedded', 'loose']) {
      expect(SourceKindSchema.safeParse(k).success).toBe(true);
    }
    expect(ConversionModeSchema.safeParse('all').success).toBe(false);
    expect(CollisionPolicySchema.safeParse('keep_both').success).toBe(false);
    expect(SourceKindSchema.safeParse('both').success).toBe(false);
  });

  it('parses all progress events', () => {
    const events = [
      {
        type: 'startedScanned',
        payload: { totalCount: 3, folderCounts: { '/a': 3 }, mkvCount: 2, srtCount: 1 }
      },
      { type: 'folderStatusUpdate', payload: { folder: '/a', status: 'done' } },
      {
        type: 'fileProcessed',
        payload: { processed: 1, converted: 2, fileCompleted: null, rootDirectory: '/a' }
      },
      { type: 'fileProcessed', payload: { processed: 1, converted: 2 } },
      { type: 'cancelled', payload: 'Interrupted.' }
    ];
    for (const e of events) expect(IpcPayloadDataSchema.safeParse(e).success).toBe(true);
    expect(
      IpcPayloadDataSchema.safeParse({ type: 'startedScanned', payload: { totalCount: 1 } }).success
    ).toBe(false);
  });

  it('parses a complete run summary and rejects a partial one', () => {
    const summary = {
      successFile: '/a',
      failureFile: '',
      seconds: 3,
      milliseconds: 120,
      folderStatuses: { '/a': 'done' },
      succeededFiles: 2,
      failedFiles: 0,
      skippedFiles: 1,
      skippedExisting: 1,
      noTracksFiles: 0,
      notStartedFiles: 0,
      sourceDeleted: 1,
      cancelled: false,
      embedded: counts,
      loose: counts
    };
    expect(RunSummarySchema.safeParse(summary).success).toBe(true);
    expect(SourceCountsSchema.safeParse(counts).success).toBe(true);
    expect(RunSummarySchema.safeParse({ ...summary, loose: undefined }).success).toBe(false);
    expect(RunSummarySchema.safeParse({ ...summary, cancelled: 'no' }).success).toBe(false);
  });

  it('parses directory stats, file stats, reports and metadata', () => {
    expect(
      DirectoryStatsSchema.safeParse({
        exists: true,
        fileCount: 2,
        totalSizeBytes: 10,
        mkvCount: 1,
        srtCount: 1,
        files: [{ name: 'a.mkv', sizeBytes: 5 }]
      }).success
    ).toBe(true);
    expect(FileStatSchema.safeParse({ name: 'a', sizeBytes: 1 }).success).toBe(true);
    expect(
      FolderReportStatusSchema.safeParse({ hasSuccess: true, hasFailure: false }).success
    ).toBe(true);
    expect(FailedFileSchema.safeParse({ path: '/a', reason: 'x' }).success).toBe(true);
    expect(
      SubtitleMetadataSchema.safeParse({
        file: 'a.ass',
        language: 'en',
        trackName: 'Loose SRT',
        codec: 'subrip',
        sourceFile: 'a.srt',
        source: 'loose'
      }).success
    ).toBe(true);
    expect(
      SubtitleMetadataSchema.safeParse({
        file: 'a.ass',
        language: 'en',
        trackName: 't',
        codec: 'subrip',
        sourceFile: 'a.srt'
      }).success
    ).toBe(false);
  });
});
