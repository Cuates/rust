import { describe, expect, it } from 'vitest';
import {
  DEFAULT_THEME,
  parseThemePreference,
  readStoredTheme,
  resolveTheme,
  THEME_STORAGE_KEY,
  toWindowTheme
} from './theme';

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

describe('toWindowTheme', () => {
  it('hands control back to the OS for system', () => {
    expect(toWindowTheme('system')).toBeNull();
  });

  it('forces the window for an explicit choice', () => {
    expect(toWindowTheme('light')).toBe('light');
    expect(toWindowTheme('dark')).toBe('dark');
  });
});

describe('readStoredTheme', () => {
  it('reads the saved preference', () => {
    const storage = { getItem: (key: string) => (key === THEME_STORAGE_KEY ? 'light' : null) };
    expect(readStoredTheme(storage)).toBe('light');
  });

  it('falls back to the default when storage throws', () => {
    const storage = {
      getItem: () => {
        throw new Error('blocked');
      }
    };
    expect(readStoredTheme(storage)).toBe(DEFAULT_THEME);
  });
});
