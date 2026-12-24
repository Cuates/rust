export type LogClass = 'log-error' | 'log-warn' | 'log-success' | 'log-header' | 'log-info' | '';

/** Maps one terminal log line to the CSS class used to colour it. First match wins. */
export function getLogClass(line: string): LogClass {
  if (line.includes('[ERROR]') || line.includes('[FATAL]') || line.includes('❌')) {
    return 'log-error';
  }
  if (line.includes('[WARN]') || line.includes('⚠') || line.includes('🗑')) {
    return 'log-warn';
  }
  if (line.includes('✓') || line.includes('✅') || line.includes('Converted')) {
    return 'log-success';
  }
  if (line.startsWith('---') || line.startsWith('🚀') || line.startsWith('📦')) {
    return 'log-header';
  }
  if (line.includes('ℹ') || line.includes('Skipping') || line.includes('⏭')) {
    return 'log-info';
  }
  return '';
}
