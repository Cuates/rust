export type LogClass = 'log-error' | 'log-warn' | 'log-success' | 'log-header' | 'log-info' | '';

/** Maps one terminal log line to the CSS class used to colour it. First match wins. */
export function getLogClass(line: string): LogClass {
  if (line.includes('[ERROR]') || line.includes('[FATAL]')) {
    return 'log-error';
  }
  if (line.includes('[WARNING]') || line.includes('[DELETED]')) {
    return 'log-warn';
  }
  if (line.includes('[SUCCESS]') || line.includes('Converted')) {
    return 'log-success';
  }
  if (line.startsWith('---')) {
    return 'log-header';
  }
  if (line.includes('[INFO]') || line.includes('[SKIPPED]') || line.includes('Skipping')) {
    return 'log-info';
  }
  return '';
}
