import { describe, it, expect } from 'vitest';
import { parseLogLine } from './logLine';

describe('parseLogLine', () => {
  it('returns the whole line when there is no marker', () => {
    expect(parseLogLine('plain text')).toEqual({ before: 'plain text', icon: null, after: '' });
  });

  it.each([
    ['❌ nope', 'error'],
    ['  | [ERROR] ⚠️ FFmpeg stream copy failed', 'warn'],
    ['✅ Success!', 'success'],
    ['⏭️ Skipping previously processed file: a.mkv', 'skip'],
    ['ℹ️ Settings are already at their defaults', 'info'],
    ['🛑 Processing execution stopped.', 'abort'],
    ['📊 Session Metrics -> retries: 2', 'metrics']
  ] as const)('maps %s to %s', (line, icon) => {
    expect(parseLogLine(line).icon).toBe(icon);
  });

  it('drops the marker and the spaces after it, keeping the prefix', () => {
    expect(parseLogLine('  | [ERROR] ⚠️  FFprobe parsing error')).toEqual({
      before: '  | [ERROR] ',
      icon: 'warn',
      after: 'FFprobe parsing error'
    });
  });

  it('uses the marker that appears first in the line', () => {
    expect(parseLogLine('❌ failed ⚠️ later').icon).toBe('error');
  });
});
