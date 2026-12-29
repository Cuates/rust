import { describe, it, expect, vi } from 'vitest';
import { matchesShortcut, registerShortcut, handleKeydown, isConflict } from './shortcuts.svelte';

describe('shortcuts.svelte.ts', () => {
  it('matchesShortcut parses and matches keyboard events', () => {
    const event = new KeyboardEvent('keydown', {
      key: 'ArrowUp',
      altKey: true,
      ctrlKey: false,
      shiftKey: false
    });

    expect(matchesShortcut(event, 'Alt+ArrowUp')).toBe(true);
    expect(matchesShortcut(event, 'Ctrl+ArrowUp')).toBe(false);
    expect(matchesShortcut(event, 'Alt+ArrowDown')).toBe(false);
  });

  it('ignores shortcuts except the About toggle while a modal dialog is open', () => {
    const start = vi.fn();
    const about = vi.fn();
    const offStart = registerShortcut({
      id: 'startConversion',
      pattern: 'Ctrl+Enter',
      action: start
    });
    const offAbout = registerShortcut({ id: 'openAbout', pattern: 'F1', action: about });
    const dialog = document.createElement('div');
    dialog.setAttribute('aria-modal', 'true');
    document.body.appendChild(dialog);

    const press = (init: KeyboardEventInit) => {
      const e = new KeyboardEvent('keydown', init);
      Object.defineProperty(e, 'target', { value: document.body });
      handleKeydown(e);
    };
    press({ key: 'Enter', ctrlKey: true });
    press({ key: 'F1' });
    expect(start).not.toHaveBeenCalled();
    expect(about).toHaveBeenCalledTimes(1);

    dialog.remove();
    press({ key: 'Enter', ctrlKey: true });
    expect(start).toHaveBeenCalledTimes(1);
    offStart();
    offAbout();
  });

  it('matches Meta patterns and, on macOS only, lets Cmd trigger Ctrl patterns', () => {
    const cmdO = new KeyboardEvent('keydown', { key: 'o', metaKey: true });
    const ctrlO = new KeyboardEvent('keydown', { key: 'o', ctrlKey: true });
    // Explicit Meta pattern.
    expect(matchesShortcut(cmdO, 'Meta+o', false)).toBe(true);
    expect(matchesShortcut(ctrlO, 'Meta+o', false)).toBe(false);
    // A Ctrl pattern: Cmd works only on macOS, Ctrl always works.
    expect(matchesShortcut(cmdO, 'Ctrl+o', true)).toBe(true);
    expect(matchesShortcut(cmdO, 'Ctrl+o', false)).toBe(false);
    expect(matchesShortcut(ctrlO, 'Ctrl+o', true)).toBe(true);
    // A pattern without modifiers must not fire while Cmd is held.
    expect(matchesShortcut(cmdO, 'o', true)).toBe(false);
    expect(isConflict('Meta+o')).toBe(false);
  });

  it('registers, triggers, and unregisters shortcuts via handleKeydown', () => {
    const actionMock = vi.fn();
    const unregister = registerShortcut({
      id: 'testAction',
      pattern: 'Ctrl+Shift+o',
      action: actionMock
    });

    // Valid trigger
    const event1 = new KeyboardEvent('keydown', {
      key: 'o',
      ctrlKey: true,
      shiftKey: true
    });
    // Need to mock target to bypass input check
    Object.defineProperty(event1, 'target', { value: document.createElement('div') });
    handleKeydown(event1);

    expect(actionMock).toHaveBeenCalledTimes(1);

    // Unregister and try again
    unregister();

    const event2 = new KeyboardEvent('keydown', {
      key: 'o',
      ctrlKey: true,
      shiftKey: true
    });
    Object.defineProperty(event2, 'target', { value: document.createElement('div') });
    handleKeydown(event2);

    expect(actionMock).toHaveBeenCalledTimes(1); // Still 1
  });

  it('skips handleKeydown inside inputs unless id is shortcut-capture-input', () => {
    const actionMock = vi.fn();
    registerShortcut({
      id: 'testInput',
      pattern: 'Ctrl+s',
      action: actionMock
    });

    const event = new KeyboardEvent('keydown', {
      key: 's',
      ctrlKey: true
    });

    // Target is an input
    const inputEl = document.createElement('input');
    Object.defineProperty(event, 'target', { value: inputEl });

    handleKeydown(event);
    expect(actionMock).not.toHaveBeenCalled();

    // Target is shortcut-capture-input
    inputEl.id = 'shortcut-capture-input';
    handleKeydown(event);
    expect(actionMock).toHaveBeenCalledTimes(1);
  });

  it('identifies shortcut conflicts', () => {
    registerShortcut({
      id: 'existingAction',
      pattern: 'Alt+k',
      action: vi.fn()
    });

    expect(isConflict('Alt+k')).toBe(true);
    expect(isConflict('Alt+K')).toBe(true); // case insensitive match
    expect(isConflict('Alt+k', 'existingAction')).toBe(false); // ignores itself
    expect(isConflict('Ctrl+k')).toBe(false);
  });

  it('isConflict also checks the saved bindings when nothing is registered', () => {
    const bindings = { addFolder: 'Ctrl+o', resetQueue: 'Ctrl+r' };
    expect(isConflict('Ctrl+O', 'resetQueue', bindings)).toBe(true);
    expect(isConflict('Ctrl+r', 'resetQueue', bindings)).toBe(false); // ignores itself
    expect(isConflict('Ctrl+j', 'resetQueue', bindings)).toBe(false);
  });
});
