import type { DirectoryStats } from '../types';
import { UI_STRINGS } from '../constants';

export function formatBytes(bytes: number) {
  if (bytes === 0) return '0 B';
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
}

export function buildTooltip(stats: DirectoryStats) {
  if (!stats.exists) return 'Issue: Directory was deleted or renamed before processing';
  if (stats.files.length === 0) return '0 media files, 0 B';

  let tooltip = '';
  for (const file of stats.files) {
    tooltip += `${file.name} (${formatBytes(file.size_bytes)})\n`;
  }
  tooltip += `\nTotal: ${stats.file_count} media files, ${formatBytes(stats.total_size_bytes)}`;
  return tooltip;
}

export function formatDuration(ms: number): string {
  const h = Math.floor(ms / 3600000);
  const m = Math.floor((ms % 3600000) / 60000);
  const s = Math.floor((ms % 60000) / 1000);
  const ms_ = Math.floor(ms % 1000);
  return [h && `${h}h`, m && `${m}m`, s && `${s}s`, `${ms_}ms`].filter(Boolean).join(' ');
}

/** " file" for exactly one file, " files" otherwise, for the queue pill. */
export function pillFilesSuffix(count: number): string {
  return count === 1 ? UI_STRINGS.PILL_FILE_SUFFIX : UI_STRINGS.PILL_FILES_SUFFIX;
}

/** Last segment of a file path, for display. Handles both Windows and POSIX separators. */
export function fileNameOf(path: string): string {
  const parts = path.split(/[\\/]/);
  return parts[parts.length - 1] || path;
}

const VERSION_NUMBER_PATTERN = /v?\d+(?:\.\d+)+/;

/** Short form of a sidecar's version banner ("9.1", "v104.0"); the banner itself when none is found. */
export function shortSidecarVersion(banner: string): string {
  return banner.match(VERSION_NUMBER_PATTERN)?.[0] ?? banner;
}
