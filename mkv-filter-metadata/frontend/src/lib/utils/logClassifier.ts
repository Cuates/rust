export function getLogClass(line: string) {
  const lower = line.toLowerCase();
  if (lower.includes('[error]') || lower.includes('[fatal]') || lower.startsWith('error'))
    return 'log-error';
  if (lower.includes('[warning]')) return 'log-warning';
  if (lower.includes('[success]') || lower.includes('success')) return 'log-success';
  if (lower.includes('[info]')) return 'log-info';
  return '';
}
