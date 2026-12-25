import { describe, it, expect, beforeEach } from 'vitest';
import '@testing-library/jest-dom/vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import ThemeToggle from './ThemeToggle.svelte';
import { config } from '#lib/stores/config.svelte.ts';

describe('ThemeToggle', () => {
  beforeEach(() => {
    config.theme = 'system';
  });

  it('marks the current theme as checked', () => {
    render(ThemeToggle);
    expect(screen.getByRole('radio', { name: 'System' })).toHaveAttribute('aria-checked', 'true');
    expect(screen.getByRole('radio', { name: 'Dark' })).toHaveAttribute('aria-checked', 'false');
  });

  it('writes the chosen theme to the shared config', async () => {
    render(ThemeToggle);
    await fireEvent.click(screen.getByRole('radio', { name: 'Dark' }));
    expect(config.theme).toBe('dark');
    expect(screen.getByRole('radio', { name: 'Dark' })).toHaveAttribute('aria-checked', 'true');
  });
});
