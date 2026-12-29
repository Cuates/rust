/**
 * Keyboard shortcut definitions and event routing.
 * Shortcuts are registered in +layout.svelte and removed on destroy.
 */

export interface Shortcut {
  id: string; // Action ID (e.g., 'addFolder')
  pattern: string; // The user-defined string like "Ctrl+O" or "Escape"
  action: () => void | Promise<void>;
}

const registry: Shortcut[] = [];

/** The only shortcut that stays active while a modal dialog is open (it closes About). */
const DIALOG_SAFE_SHORTCUT_ID = 'openAbout';

// Helper to parse "Ctrl+Shift+X"
function parseShortcutPattern(pattern: string) {
  const parts = pattern.toLowerCase().split('+');
  return {
    ctrl: parts.includes('ctrl'),
    meta: parts.includes('meta') || parts.includes('cmd'),
    shift: parts.includes('shift'),
    alt: parts.includes('alt'),
    key: parts[parts.length - 1]
  };
}

/** True on macOS, where Cmd is the usual shortcut modifier. */
function isMacPlatform(): boolean {
  return typeof navigator !== 'undefined' && /Mac|iPhone|iPad/i.test(navigator.platform ?? '');
}

export function matchesShortcut(
  event: KeyboardEvent,
  pattern: string,
  mac: boolean = isMacPlatform()
): boolean {
  const parsed = parseShortcutPattern(pattern);
  const keyMatch =
    event.key.toLowerCase() === parsed.key || event.code.toLowerCase() === parsed.key;
  // On macOS a "Ctrl" pattern is also triggered by Cmd, so the defaults feel native there.
  const ctrlMatch = parsed.ctrl ? event.ctrlKey || (mac && event.metaKey) : !event.ctrlKey;
  const metaMatch = parsed.meta ? event.metaKey : mac && parsed.ctrl ? true : !event.metaKey;
  const shiftMatch = parsed.shift === event.shiftKey;
  const altMatch = parsed.alt === event.altKey;
  return keyMatch && ctrlMatch && metaMatch && shiftMatch && altMatch;
}

export function registerShortcut(shortcut: Shortcut): () => void {
  registry.push(shortcut);
  return () => {
    const idx = registry.indexOf(shortcut);
    if (idx !== -1) registry.splice(idx, 1);
  };
}

export function handleKeydown(event: KeyboardEvent): void {
  // Skip when focus is inside an input, textarea, or select.
  const target = event.target as HTMLElement;
  if (
    ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName) &&
    target.id !== 'shortcut-capture-input'
  )
    return;

  // While a modal dialog is open only the About toggle works, so Ctrl+Enter cannot start a run
  // behind a confirmation. The dialogs close themselves with Escape.
  const dialogOpen =
    typeof document !== 'undefined' && document.querySelector('[aria-modal="true"]') !== null;

  for (const shortcut of registry) {
    if (dialogOpen && shortcut.id !== DIALOG_SAFE_SHORTCUT_ID) continue;
    if (matchesShortcut(event, shortcut.pattern)) {
      event.preventDefault();
      void shortcut.action();
      return;
    }
  }
}

/**
 * True when `newPattern` is already used by another shortcut. `bindings` (id to pattern) adds the
 * saved settings to the live registry, which only holds the shortcuts of the page that is open.
 */
export function isConflict(
  newPattern: string,
  ignoreId?: string,
  bindings: Record<string, string> = {}
): boolean {
  const n = parseShortcutPattern(newPattern);
  const patterns = [
    ...registry.filter((s) => s.id !== ignoreId).map((s) => s.pattern),
    ...Object.entries(bindings)
      .filter(([id]) => id !== ignoreId)
      .map(([, pattern]) => pattern)
  ];
  return patterns.some((pattern) => {
    const e = parseShortcutPattern(pattern);
    return (
      e.key === n.key &&
      e.ctrl === n.ctrl &&
      e.meta === n.meta &&
      e.shift === n.shift &&
      e.alt === n.alt
    );
  });
}
