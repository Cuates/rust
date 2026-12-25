import { describe, it, expect } from 'vitest';
import { getLogClass } from './logClassifier';

describe('getLogClass', () => {
  it.each([
    ['  | [ERROR] FFprobe failed', 'log-error'],
    ['[FATAL] PANIC', 'log-error'],
    ['❌ nope', 'log-error'],
    ['[WARN] careful', 'log-warn'],
    ['  | ⚠️  Source kept (encoding was guessed): a.srt', 'log-warn'],
    ['  | 🗑️  Source deleted: a.srt', 'log-warn'],
    ['✓ Converted stream 2 [lang: eng] → a.ass', 'log-success'],
    ['  | ✅ Converted: a.ass', 'log-success'],
    ['--- header', 'log-header'],
    ['🚀 Initializing Core Engine Components...', 'log-header'],
    ['📦 Sidecar ffmpeg: 9.1', 'log-header'],
    ['  ℹ No convertible subtitle tracks', 'log-info'],
    ['⏭️  Skipping previously converted file: a.mkv', 'log-info'],
    ['  | ⏭️  Output already exists, skipped: a.srt', 'log-info'],
    ['📄 Loose SRT: a.srt', '']
  ])('classifies %j as %j', (line, expected) => {
    expect(getLogClass(line)).toBe(expected);
  });

  it('prefers error over warning and success', () => {
    expect(getLogClass('[ERROR] ⚠ Converted')).toBe('log-error');
    expect(getLogClass('⚠ Converted')).toBe('log-warn');
  });
});
