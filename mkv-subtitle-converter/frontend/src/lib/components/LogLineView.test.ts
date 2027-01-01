import { describe, it, expect } from 'vitest';
import '@testing-library/jest-dom/vitest';
import { render, screen } from '@testing-library/svelte';
import LogLineView from './LogLineView.svelte';

describe('LogLineView', () => {
  it('draws an icon in place of the marker and keeps the rest of the text', () => {
    const { container } = render(LogLineView, { line: '  | [WARNING] Source kept: a.srt' });
    expect(screen.getByRole('img', { name: 'warn' })).toBeInTheDocument();
    expect(container.querySelector('svg')).not.toBeNull();
    expect(container).toHaveTextContent('| Source kept: a.srt');
    expect(container).not.toHaveTextContent('[WARNING]');
  });

  it('renders a line without a marker as plain text', () => {
    const { container } = render(LogLineView, { line: 'Mode: Both' });
    expect(container).toHaveTextContent('Mode: Both');
    expect(container.querySelector('svg')).toBeNull();
  });
});
