import { describe, it, expect } from 'vitest';
import '@testing-library/jest-dom/vitest';
import { render, screen, fireEvent } from '@testing-library/svelte';
import ConversionPanel from './ConversionPanel.svelte';

const baseProps = {
  mode: 'embedded' as const,
  collision: 'skip' as const,
  deleteSource: true,
  recursive: false,
  mkvCount: 12,
  srtCount: 3
};

describe('ConversionPanel', () => {
  it('shows a card per mode with live counts', () => {
    render(ConversionPanel, { props: baseProps });
    expect(screen.getByTestId('mode-embedded')).toHaveTextContent('12 MKV');
    expect(screen.getByTestId('mode-loose')).toHaveTextContent('3 SRT');
    expect(screen.getByTestId('mode-both')).toHaveTextContent('15 files');
  });

  it('selects the current mode and lets the user switch', async () => {
    render(ConversionPanel, { props: baseProps });
    const embedded = screen.getByRole('radio', { name: /Embedded/ });
    const loose = screen.getByRole('radio', { name: /Loose/ });
    expect(embedded).toBeChecked();
    await fireEvent.click(loose);
    expect(loose).toBeChecked();
    expect(embedded).not.toBeChecked();
  });

  it('exposes the three modes and three policies as radio groups', () => {
    render(ConversionPanel, { props: baseProps });
    expect(screen.getAllByRole('radio')).toHaveLength(6);
    expect(screen.getByRole('radio', { name: 'Skip' })).toBeChecked();
    expect(screen.getByRole('radio', { name: 'Overwrite' })).not.toBeChecked();
    expect(screen.getByRole('radio', { name: 'Keep both' })).not.toBeChecked();
  });

  it('explains the selected collision policy', async () => {
    render(ConversionPanel, { props: baseProps });
    expect(screen.getByText(/Keep the existing .ass file/)).toBeInTheDocument();
    await fireEvent.click(screen.getByRole('radio', { name: 'Overwrite' }));
    expect(screen.getByText(/previously converted MKVs run again/)).toBeInTheDocument();
  });

  it('disables the delete toggle in Embedded mode and enables it otherwise', async () => {
    render(ConversionPanel, { props: baseProps });
    const del = screen.getByTestId('delete-source');
    expect(del).toBeDisabled();
    expect(screen.getByText('Only applies to loose .srt files.')).toBeInTheDocument();

    await fireEvent.click(screen.getByRole('radio', { name: /Loose/ }));
    expect(del).toBeEnabled();
    expect(screen.getByText(/Permanent: the .srt is removed/)).toBeInTheDocument();

    await fireEvent.click(screen.getByRole('radio', { name: /Both/ }));
    expect(del).toBeEnabled();
  });

  it('toggles delete-source and subfolders', async () => {
    render(ConversionPanel, { props: { ...baseProps, mode: 'loose' as const } });
    const del = screen.getByTestId('delete-source');
    expect(del).toBeChecked();
    await fireEvent.click(del);
    expect(del).not.toBeChecked();

    const sub = screen.getByRole('switch', { name: /Include subfolders/ });
    expect(sub).not.toBeChecked();
    await fireEvent.click(sub);
    expect(sub).toBeChecked();
  });

  it('disables every control while a run is active', () => {
    render(ConversionPanel, { props: { ...baseProps, mode: 'loose' as const, disabled: true } });
    for (const radio of screen.getAllByRole('radio')) expect(radio).toBeDisabled();
    expect(screen.getByRole('switch', { name: /Include subfolders/ })).toBeDisabled();
    expect(screen.getByTestId('delete-source')).toBeDisabled();
  });

  it('shows the read-only ASS style chip', () => {
    render(ConversionPanel, { props: baseProps });
    expect(screen.getByText(/Trebuchet MS/)).toBeInTheDocument();
  });
});
