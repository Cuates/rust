import { describe, it, expect } from 'vitest';
import { parseLogLine } from './logLine';

describe('parseLogLine', () => {
  it('returns the whole line when there is no marker', () => {
    expect(parseLogLine('plain text')).toEqual({ before: 'plain text', icon: null, after: '' });
  });

  it.each([
    ['[ERROR] nope', 'error'],
    ['  | [FATAL] spawn failed', 'error'],
    ['  | [WARNING] FFmpeg stream copy failed', 'warn'],
    ['[SUCCESS] Success!', 'success'],
    ['[SKIPPED] Skipping previously processed file: a.mkv', 'skip'],
    ['[INFO] Settings are already at their defaults', 'info'],
    ['[STOPPED] Processing execution stopped.', 'abort'],
    ['[METRICS] Session Metrics -> retries: 2', 'metrics']
  ] as const)('maps %s to %s', (line, icon) => {
    expect(parseLogLine(line).icon).toBe(icon);
  });

  it('drops the label and the spaces after it, keeping the prefix', () => {
    expect(parseLogLine('  | [WARNING]  FFprobe parsing error')).toEqual({
      before: '  | ',
      icon: 'warn',
      after: 'FFprobe parsing error'
    });
  });

  it('uses the label that appears first in the line', () => {
    expect(parseLogLine('[ERROR] failed [WARNING] later').icon).toBe('error');
  });
});
