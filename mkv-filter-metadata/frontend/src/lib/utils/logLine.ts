/** Icon key a log marker is shown as; the UI maps each key to a Lucide icon. */
export type LogIconKey = 'warn' | 'success' | 'error' | 'skip' | 'info' | 'abort' | 'metrics';

/** Emoji/symbol markers the backend and UI put in log lines. Longer forms come before their bare symbol. */
const MARKERS: ReadonlyArray<readonly [string, LogIconKey]> = [
  ['⚠\uFE0F', 'warn'],
  ['⚠', 'warn'],
  ['✅', 'success'],
  ['❌', 'error'],
  ['⏭\uFE0F', 'skip'],
  ['⏭', 'skip'],
  ['ℹ\uFE0F', 'info'],
  ['ℹ', 'info'],
  ['🛑', 'abort'],
  ['📊', 'metrics']
];

export interface ParsedLogLine {
  before: string;
  icon: LogIconKey | null;
  after: string;
}

/**
 * Splits a log line around its first marker so the UI can draw an icon in its place.
 * The raw line is never modified. Saved and copied logs are plain text: the backend writes
 * these markers as labels such as `[SUCCESS]` (see `plain_log_line` in `backend/src/process.rs`).
 */
export function parseLogLine(line: string): ParsedLogLine {
  let best: { index: number; marker: string; icon: LogIconKey } | null = null;
  for (const [marker, icon] of MARKERS) {
    const index = line.indexOf(marker);
    if (index !== -1 && (best === null || index < best.index)) {
      best = { index, marker, icon };
    }
  }
  if (best === null) return { before: line, icon: null, after: '' };
  return {
    before: line.slice(0, best.index),
    icon: best.icon,
    after: line.slice(best.index + best.marker.length).replace(/^\s+/, '')
  };
}
