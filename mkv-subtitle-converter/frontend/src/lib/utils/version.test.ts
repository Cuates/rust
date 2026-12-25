import { describe, it, expect } from 'vitest';
import { shortToolVersion } from './version';

describe('shortToolVersion', () => {
  it('extracts the number from a banner line', () => {
    expect(shortToolVersion('ffmpeg version 9.1-essentials_build-www.gyan.dev Copyright')).toBe(
      '9.1'
    );
    expect(shortToolVersion('ffprobe version n9.1.2-12-gabcdef')).toBe('9.1.2');
  });

  it('returns an empty string when there is no version', () => {
    expect(shortToolVersion('')).toBe('');
    expect(shortToolVersion('Unknown')).toBe('');
  });
});
