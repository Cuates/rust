import { describe, it, expect } from 'vitest';
import { parseLogLine } from './logLine';

describe('parseLogLine', () => {
  it('returns the whole line when there is no marker', () => {
    expect(parseLogLine('plain text')).toEqual({ before: 'plain text', icon: null, after: '' });
  });

  it.each([
    ['❌ nope', 'error'],
    ['  | ⚠️  Source kept: a.srt', 'warn'],
    ['  | 🗑️  Source deleted: a.srt', 'trash'],
    ['✓ Converted stream 2', 'check'],
    ['  | ✅ Converted: a.ass', 'success'],
    ['🚀 Initializing', 'rocket'],
    ['📦 Sidecar ffmpeg: 9.1', 'package'],
    ['  ℹ No convertible tracks', 'info'],
    ['⏭️  Skipping file', 'skip'],
    ['📄 Loose SRT: a.srt', 'file'],
    ['🔍 Probing: a.mkv', 'probe'],
    ['🛑 Processing aborted.', 'abort']
  ] as const)('maps %s to %s', (line, icon) => {
    expect(parseLogLine(line).icon).toBe(icon);
  });

  it('drops the marker and the spaces after it, keeping the prefix', () => {
    expect(parseLogLine('  | ⚠️  Source kept: a.srt')).toEqual({
      before: '  | ',
      icon: 'warn',
      after: 'Source kept: a.srt'
    });
  });
});
