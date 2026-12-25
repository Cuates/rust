/**
 * Short version of an FFmpeg/FFprobe banner line: "ffmpeg version 9.1-essentials_build-www.gyan.dev
 * Copyright …" becomes "9.1". Returns an empty string when there is nothing usable.
 */
export function shortToolVersion(banner: string): string {
  const match = /version\s+n?(\d+(?:\.\d+)*)/i.exec(banner);
  return match ? match[1] : '';
}
