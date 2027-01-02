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

describe('tool version cache', () => {
  it('round-trips and tolerates damage', async () => {
    const { cacheToolVersions, readCachedToolVersions } = await import('./version.ts');
    localStorage.clear();
    expect(readCachedToolVersions()).toEqual({ ffmpeg: '', ffprobe: '' });
    cacheToolVersions({ ffmpeg: 'ffmpeg version 9.1', ffprobe: 'ffprobe version 9.1' });
    expect(readCachedToolVersions().ffmpeg).toBe('ffmpeg version 9.1');
    localStorage.setItem('mkv-subtitle-converter-tool-versions', '{bad');
    expect(readCachedToolVersions()).toEqual({ ffmpeg: '', ffprobe: '' });
  });
});
