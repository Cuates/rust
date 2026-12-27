/** Splits a comma-separated field into trimmed, non-empty values. */
export function parseList(value: string): string[] {
  return value
    .split(',')
    .map((item) => item.trim())
    .filter((item) => item !== '');
}

/** Suggests an export name from the last folder in the path and the UTC time. */
export function defaultExportName(rootPath: string, now: Date): string {
  const folder = rootPath.split(/[/\\]/).filter(Boolean).pop() ?? '';
  const name = folder.replace(/:/g, '') || 'export';
  const timestamp = now.toISOString().split('.')[0].replace(/:/g, '-').replace('T', '_');
  return `${name}_${timestamp}.json`;
}

/** True when a backend error is about the root folder rather than the search itself. */
export function isRootPathError(message: string): boolean {
  return /^(Path is not absolute|Path does not exist|Path is not a directory|Cannot read)\b/.test(
    message
  );
}

/** Trims a pasted path and removes one pair of surrounding quotes, as Explorer's "Copy as path" adds. */
export function cleanRootPath(value: string): string {
  const trimmed = value.trim();
  const quoted = /^(["'])(.*)\1$/.exec(trimmed);
  return quoted ? quoted[2].trim() : trimmed;
}
