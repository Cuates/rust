import { describe, expect, it } from 'vitest';
import { DEFAULT_THEME, parseThemePreference, resolveTheme } from './theme';

describe('parseThemePreference', () => {
  it.each(['light', 'system', 'dark'])('keeps the saved value %s', (value) => {
    expect(parseThemePreference(value)).toBe(value);
  });

  it.each([null, undefined, '', 'blue', 42])('falls back to dark for %s', (value) => {
    expect(parseThemePreference(value)).toBe('dark');
  });

  it('defaults to dark', () => {
    expect(DEFAULT_THEME).toBe('dark');
  });
});

describe('resolveTheme', () => {
  it('follows the operating system only for system', () => {
    expect(resolveTheme('system', true)).toBe('dark');
    expect(resolveTheme('system', false)).toBe('light');
  });

  it('ignores the operating system for an explicit choice', () => {
    expect(resolveTheme('light', true)).toBe('light');
    expect(resolveTheme('dark', false)).toBe('dark');
  });
});
