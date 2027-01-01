import { describe, it, expect } from 'vitest';
import { getLogClass } from './logClassifier';

describe('getLogClass', () => {
  it.each([
    ['  | [ERROR] FFprobe failed', 'log-error'],
    ['[FATAL] PANIC', 'log-error'],
    ['  | [WARNING] Source kept (encoding was guessed): a.srt', 'log-warn'],
    ['  | [DELETED] Source deleted: a.srt', 'log-warn'],
    ['[SUCCESS] Converted stream 2 [lang: eng] → a.ass', 'log-success'],
    ['  | [SUCCESS] Converted: a.ass', 'log-success'],
    ['--- header', 'log-header'],
    ['[INFO] Initializing Core Engine Components...', 'log-info'],
    ['[INFO] Sidecar ffmpeg: 9.1', 'log-info'],
    ['  [INFO] No convertible subtitle tracks', 'log-info'],
    ['[SKIPPED] Skipping previously converted file: a.mkv', 'log-info'],
    ['  | [SKIPPED] Output already exists, skipped: a.srt', 'log-info'],
    ['[STOPPED] Processing aborted.', '']
  ])('classifies %j as %j', (line, expected) => {
    expect(getLogClass(line)).toBe(expected);
  });

  it('prefers error over warning and success', () => {
    expect(getLogClass('[ERROR] [WARNING] Converted')).toBe('log-error');
    expect(getLogClass('[WARNING] Converted')).toBe('log-warn');
  });
});
