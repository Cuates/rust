/** Icon key a log marker is shown as; the UI maps each key to a Lucide icon. */
export type LogIconKey = 'warn' | 'success' | 'error' | 'skip' | 'info' | 'abort' | 'metrics';

/** Text labels the backend and UI put in log lines; each is drawn as an icon on screen. */
const MARKERS: ReadonlyArray<readonly [string, LogIconKey]> = [
  ['[WARNING]', 'warn'],
  ['[SUCCESS]', 'success'],
  ['[ERROR]', 'error'],
  ['[FATAL]', 'error'],
  ['[SKIPPED]', 'skip'],
  ['[INFO]', 'info'],
  ['[STOPPED]', 'abort'],
  ['[METRICS]', 'metrics']
];

export interface ParsedLogLine {
  before: string;
  icon: LogIconKey | null;
  after: string;
}

/**
 * Splits a log line around its first label so the UI can draw an icon in its place.
 * The raw line is never modified, so saved and copied logs keep the plain-text labels.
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
