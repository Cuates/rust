export type ThemePreference = 'light' | 'system' | 'dark';
export type ResolvedTheme = 'light' | 'dark';

export const THEME_STORAGE_KEY = 'file-finder-theme';
/** Native window color per theme; must match `--bg` in styles/app.scss. */
export const WINDOW_BACKGROUND: Record<ResolvedTheme, string> = {
  dark: '#202020',
  light: '#f3f3f3'
};
export const DEFAULT_THEME: ThemePreference = 'dark';

export function parseThemePreference(value: unknown): ThemePreference {
  return value === 'light' || value === 'system' || value === 'dark' ? value : DEFAULT_THEME;
}

export function resolveTheme(
  preference: ThemePreference,
  systemPrefersDark: boolean
): ResolvedTheme {
  if (preference === 'system') return systemPrefersDark ? 'dark' : 'light';
  return preference;
}

/** Window theme to request from Tauri: `null` hands control back to the operating system. */
export function toWindowTheme(preference: ThemePreference): ResolvedTheme | null {
  return preference === 'system' ? null : preference;
}

/** The saved preference, or the default when nothing is saved or storage cannot be read. */
export function readStoredTheme(storage: Pick<Storage, 'getItem'>): ThemePreference {
  try {
    return parseThemePreference(storage.getItem(THEME_STORAGE_KEY));
  } catch {
    return DEFAULT_THEME;
  }
}
