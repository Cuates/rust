import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import ProgressRing from './ProgressRing.svelte';

describe('ProgressRing.svelte', () => {
  it('exposes progress through the progressbar role', () => {
    render(ProgressRing, { percent: 42 });
    const ring = screen.getByRole('progressbar', { name: 'Overall progress' });
    expect(ring).toHaveAttribute('aria-valuenow', '42');
    expect(ring).toHaveAttribute('aria-valuemin', '0');
    expect(ring).toHaveAttribute('aria-valuemax', '100');
    expect(screen.getByText('42%')).toBeInTheDocument();
  });

  it('clamps values outside 0-100', () => {
    const { unmount } = render(ProgressRing, { percent: 140 });
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '100');
    unmount();
    render(ProgressRing, { percent: -5 });
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '0');
  });

  it('treats non-finite values as 0', () => {
    render(ProgressRing, { percent: Number.NaN });
    expect(screen.getByRole('progressbar')).toHaveAttribute('aria-valuenow', '0');
  });

  it('draws a full arc offset of zero at 100% and a full circumference at 0%', () => {
    const { container, unmount } = render(ProgressRing, { percent: 100 });
    expect(Number(container.querySelector('.arc')?.getAttribute('stroke-dashoffset'))).toBeCloseTo(
      0
    );
    unmount();
    const zero = render(ProgressRing, { percent: 0 });
    const arc = zero.container.querySelector('.arc');
    expect(arc?.getAttribute('stroke-dashoffset')).toBe(arc?.getAttribute('stroke-dasharray'));
  });

  it('honours a custom label and size', () => {
    render(ProgressRing, { percent: 10, size: 64, label: 'Upload' });
    const ring = screen.getByRole('progressbar', { name: 'Upload' });
    expect(ring).toHaveStyle({ width: '64px', height: '64px' });
  });
});
