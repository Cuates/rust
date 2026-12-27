import { describe, expect, it } from 'vitest';
import { cleanRootPath, defaultExportName, isRootPathError, parseList } from './search-input';

describe('parseList', () => {
  it('trims values and drops empty ones', () => {
    expect(parseList(' .xml, json ,, *Temp* ,')).toEqual(['.xml', 'json', '*Temp*']);
  });

  it('returns nothing for a blank field', () => {
    expect(parseList('  ')).toEqual([]);
  });
});

describe('defaultExportName', () => {
  const now = new Date('2026-12-24T19:05:09.123Z');

  it.each([
    ['C:\\Users\\me\\Documents', 'Documents_2026-12-24_19-05-09.json'],
    ['/home/me/data/', 'data_2026-12-24_19-05-09.json'],
    ['C:\\', 'C_2026-12-24_19-05-09.json'],
    ['/', 'export_2026-12-24_19-05-09.json']
  ])('names the export for %s', (root, expected) => {
    expect(defaultExportName(root, now)).toBe(expected);
  });
});

describe('isRootPathError', () => {
  it('separates root folder errors from other failures', () => {
    expect(isRootPathError('Path is not absolute: .')).toBe(true);
    expect(isRootPathError('Path does not exist: /nope')).toBe(true);
    expect(isRootPathError('Path is not a directory: /a.txt')).toBe(true);
    expect(isRootPathError('Cannot read /root: Permission denied')).toBe(true);
    expect(isRootPathError('Invalid exclusion pattern "[a"')).toBe(false);
    expect(isRootPathError('')).toBe(false);
  });
});

describe('cleanRootPath', () => {
  it('trims and removes one pair of surrounding quotes', () => {
    expect(cleanRootPath('  C:\\Users\\me  ')).toBe('C:\\Users\\me');
    expect(cleanRootPath('"C:\\Users\\my files"')).toBe('C:\\Users\\my files');
    expect(cleanRootPath("'/home/me'")).toBe('/home/me');
    expect(cleanRootPath('   ')).toBe('');
  });

  it('leaves unmatched quotes alone', () => {
    expect(cleanRootPath('"C:\\Users')).toBe('"C:\\Users');
  });
});
