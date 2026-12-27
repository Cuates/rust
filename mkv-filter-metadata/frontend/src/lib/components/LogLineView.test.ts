import { describe, it, expect } from 'vitest';
import { render, screen } from '@testing-library/svelte';
import LogLineView from './LogLineView.svelte';

describe('LogLineView', () => {
  it('draws an icon in place of the label and keeps the rest of the text', () => {
    const { container } = render(LogLineView, { line: '  | [WARNING] Stream copy failed' });
    expect(screen.getByRole('img', { name: 'warn' })).toBeInTheDocument();
    expect(container.querySelector('svg')).not.toBeNull();
    expect(container).toHaveTextContent('Stream copy failed');
    expect(container).not.toHaveTextContent('[WARNING]');
  });

  it('renders a line without a marker as plain text', () => {
    const { container } = render(LogLineView, { line: 'Scanning /media (12 files)' });
    expect(container).toHaveTextContent('Scanning /media (12 files)');
    expect(container.querySelector('svg')).toBeNull();
  });
});
