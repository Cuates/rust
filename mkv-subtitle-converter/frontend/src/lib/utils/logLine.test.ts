import { describe, it, expect } from 'vitest';
import { parseLogLine } from './logLine';

describe('parseLogLine', () => {
  it('returns the whole line when there is no label', () => {
    expect(parseLogLine('plain text')).toEqual({ before: 'plain text', icon: null, after: '' });
  });

  it.each([
    ['  | [ERROR] nope', 'error'],
    ['[FATAL] PANIC', 'error'],
    ['  | [WARNING] Source kept: a.srt', 'warn'],
    ['  | [DELETED] Source deleted: a.srt', 'trash'],
    ['[SUCCESS] Converted stream 2', 'success'],
    ['  | [SUCCESS] Converted: a.ass', 'success'],
    ['[INFO] Initializing', 'info'],
    ['  [INFO] No convertible tracks', 'info'],
    ['[SKIPPED] Skipping file', 'skip'],
    ['[STOPPED] Processing aborted.', 'abort']
  ] as const)('maps %s to %s', (line, icon) => {
    expect(parseLogLine(line).icon).toBe(icon);
  });

  it('drops the label and the spaces after it, keeping the prefix', () => {
    expect(parseLogLine('  | [WARNING]  Source kept: a.srt')).toEqual({
      before: '  | ',
      icon: 'warn',
      after: 'Source kept: a.srt'
    });
  });
});
