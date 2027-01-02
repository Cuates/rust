import { TOOL_VERSIONS_STORAGE_KEY } from '#lib/constants.ts';

/**
 * Short version of an FFmpeg/FFprobe banner line: "ffmpeg version 9.1-essentials_build-www.gyan.dev
 * Copyright …" becomes "9.1". Returns an empty string when there is nothing usable.
 */
export function shortToolVersion(banner: string): string {
  const match = /version\s+n?(\d+(?:\.\d+)*)/i.exec(banner);
  return match ? match[1] : '';
}

export interface ToolVersions {
  ffmpeg: string;
  ffprobe: string;
}

/** Reads the versions kept from the last launch; empty strings when none or unreadable. */
export function readCachedToolVersions(): ToolVersions {
  try {
    const raw: unknown = JSON.parse(localStorage.getItem(TOOL_VERSIONS_STORAGE_KEY) ?? 'null');
    if (typeof raw === 'object' && raw !== null) {
      const { ffmpeg, ffprobe } = raw as Partial<ToolVersions>;
      return {
        ffmpeg: typeof ffmpeg === 'string' ? ffmpeg : '',
        ffprobe: typeof ffprobe === 'string' ? ffprobe : ''
      };
    }
  } catch {
    /* no storage or damaged value */
  }
  return { ffmpeg: '', ffprobe: '' };
}

export function cacheToolVersions(versions: ToolVersions): void {
  try {
    localStorage.setItem(TOOL_VERSIONS_STORAGE_KEY, JSON.stringify(versions));
  } catch {
    /* cache only */
  }
}
