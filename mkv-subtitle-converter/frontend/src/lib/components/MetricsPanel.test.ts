import { describe, it, expect, vi } from 'vitest';
import '@testing-library/jest-dom/vitest';
import { render, screen } from '@testing-library/svelte';
import MetricsPanel from './MetricsPanel.svelte';

vi.mock('#lib/utils/formatters.ts', () => ({
  formatDuration: (s: number, ms: number = 0) => `${s}s ${ms}ms`
}));

describe('MetricsPanel Component', () => {
  it('renders all metrics correctly', () => {
    render(MetricsPanel, {
      props: {
        totalFiles: 10,
        filesProcessed: 5,
        tracksConverted: 12,
        progress: 50,
        elapsedSeconds: 15,
        elapsedMs: 500,
        status: 'processing'
      }
    });

    expect(screen.getByText('Files Found')).toBeInTheDocument();
    expect(screen.getByText('10')).toBeInTheDocument();

    expect(screen.getByText('Files Processed')).toBeInTheDocument();
    expect(screen.getByText('5')).toBeInTheDocument();

    expect(screen.getByText('Subtitles Converted')).toBeInTheDocument();
    expect(screen.getByText('12')).toBeInTheDocument();

    expect(screen.getByText('Elapsed Time')).toBeInTheDocument();
    expect(screen.getByText('15s 500ms')).toBeInTheDocument();
  });

  it('renders progress bar and status when processing', () => {
    const { container } = render(MetricsPanel, {
      props: {
        totalFiles: 10,
        filesProcessed: 5,
        tracksConverted: 12,
        progress: 50,
        elapsedSeconds: 15,
        elapsedMs: 500,
        status: 'processing'
      }
    });

    expect(screen.getByText('Processing…')).toBeInTheDocument();
    expect(screen.getByText('50%')).toBeInTheDocument();

    // Check if the progress fill element has the correct width style
    const fillElement = container.querySelector('.progress-fill') as HTMLElement;
    expect(fillElement).not.toBeNull();
    expect(fillElement.style.width).toBe('50%');
  });

  it('does not render progress bar when idle', () => {
    const { container } = render(MetricsPanel, {
      props: {
        totalFiles: 0,
        filesProcessed: 0,
        tracksConverted: 0,
        progress: 0,
        elapsedSeconds: 0,
        elapsedMs: 0,
        status: 'idle'
      }
    });

    expect(screen.queryByText('Processing…')).toBeNull();
    expect(container.querySelector('.progress-bar')).toBeNull();
  });

  it('renders correctly when status is done', () => {
    const { container } = render(MetricsPanel, {
      props: {
        totalFiles: 10,
        filesProcessed: 10,
        tracksConverted: 12,
        progress: 100,
        elapsedSeconds: 15,
        elapsedMs: 500,
        status: 'done'
      }
    });

    expect(screen.getByText('Complete')).toBeInTheDocument();
    const fillElement = container.querySelector('.progress-fill') as HTMLElement;
    expect(fillElement.classList.contains('done')).toBe(true);
  });

  it('renders correctly when status is cancelled', () => {
    const { container } = render(MetricsPanel, {
      props: {
        totalFiles: 10,
        filesProcessed: 5,
        tracksConverted: 6,
        progress: 50,
        elapsedSeconds: 15,
        elapsedMs: 500,
        status: 'cancelled'
      }
    });

    expect(screen.getByText('Cancelled')).toBeInTheDocument();
    const fillElement = container.querySelector('.progress-fill') as HTMLElement;
    expect(fillElement.classList.contains('cancelled')).toBe(true);
  });

  it('renders ETA when provided', () => {
    render(MetricsPanel, {
      props: {
        totalFiles: 10,
        filesProcessed: 5,
        tracksConverted: 6,
        progress: 50,
        elapsedSeconds: 15,
        elapsedMs: 500,
        status: 'processing'
      }
    });

    expect(screen.getByText('(ETA: 15s 500ms)')).toBeInTheDocument();
  });

  it('renders dashed elapsed time when no time has passed', () => {
    render(MetricsPanel, {
      props: {
        totalFiles: 0,
        filesProcessed: 0,
        tracksConverted: 0,
        progress: 0,
        elapsedSeconds: 0,
        elapsedMs: 0,
        status: 'idle'
      }
    });

    expect(screen.getByText('—')).toBeInTheDocument();
    vi.useRealTimers();
  });

  it('renders cancelled status properly', () => {
    const { container } = render(MetricsPanel, {
      props: {
        totalFiles: 10,
        filesProcessed: 5,
        filesSucceeded: 4,
        filesFailed: 1,
        filesSkipped: 0,
        tracksConverted: 5,
        progress: 0,
        elapsedSeconds: 0,
        elapsedMs: 0,
        status: 'cancelled'
      }
    });

    expect(screen.getByText('Cancelled')).toBeInTheDocument();

    // The progress bar should have cancelled class
    const fill = container.querySelector('.progress-fill');
    expect(fill).toHaveClass('cancelled');
    expect(fill).not.toHaveClass('done');
  });

  it('renders ETA properly when hours, minutes, and seconds exist', () => {
    vi.useFakeTimers();

    render(MetricsPanel, {
      props: {
        totalFiles: 2,
        filesProcessed: 1,
        filesSucceeded: 0,
        filesFailed: 0,
        filesSkipped: 0,
        tracksConverted: 0,
        progress: 50,
        elapsedSeconds: 3723,
        elapsedMs: 0,
        status: 'processing'
      }
    });

    // 1 processed, 1 remaining.
    // Elapsed = 3723000 ms.
    // ETA = 3723000 * 1 = 3723000 ms.
    // Which is 1h 2m 3s 0ms
    expect(screen.getByText(/\(ETA: 1h 2m 3s 0ms\)/)).toBeInTheDocument();
    vi.useRealTimers();
  });

  it('renders ETA properly when only milliseconds exist', () => {
    vi.useFakeTimers();

    render(MetricsPanel, {
      props: {
        totalFiles: 2,
        filesProcessed: 1,
        filesSucceeded: 0,
        filesFailed: 0,
        filesSkipped: 0,
        tracksConverted: 0,
        progress: 50,
        elapsedSeconds: 0,
        elapsedMs: 500,
        status: 'processing'
      }
    });

    // 1 processed, 1 remaining.
    // Elapsed = 500 ms.
    // ETA = 500 * 1 = 500 ms.
    expect(screen.getByText(/\(ETA: 500ms\)/)).toBeInTheDocument();
    vi.useRealTimers();
  });

  it('renders no ETA when processing but no files are processed yet', () => {
    render(MetricsPanel, {
      props: {
        totalFiles: 10,
        filesProcessed: 0,
        filesSucceeded: 0,
        filesFailed: 0,
        filesSkipped: 0,
        tracksConverted: 0,
        progress: 0,
        elapsedSeconds: 5,
        elapsedMs: 0,
        status: 'processing'
      }
    });

    expect(screen.getByText('Processing…')).toBeInTheDocument();
    expect(screen.queryByText(/\(ETA:/)).not.toBeInTheDocument();
  });

  it('renders No Tracks count when filesNoTracks > 0', () => {
    render(MetricsPanel, {
      props: {
        totalFiles: 10,
        filesProcessed: 10,
        filesSucceeded: 2,
        filesFailed: 3,
        filesSkipped: 4,
        filesNoTracks: 1, // <- the new prop
        tracksConverted: 5,
        progress: 100,
        elapsedSeconds: 5,
        elapsedMs: 0,
        status: 'done'
      }
    });

    expect(screen.getByText('No Tracks')).toBeInTheDocument();

    const metricCard = screen.getByTestId('no-tracks-metric');
    const valueEl = metricCard.querySelector('.metric-value');
    expect(valueEl).toHaveTextContent('1');
  });
});

describe('MetricsPanel loose and existing-file metrics', () => {
  const base = {
    totalFiles: 5,
    filesProcessed: 5,
    tracksConverted: 4,
    progress: 100,
    elapsedSeconds: 1,
    elapsedMs: 0
  };

  it('shows the MKV and SRT breakdown under Files Found', () => {
    render(MetricsPanel, { props: { ...base, status: 'processing', mkvFound: 3, srtFound: 2 } });
    expect(screen.getByTestId('found-breakdown')).toHaveTextContent('3 MKV · 2 SRT');
  });

  it('lists only the sources that were found', () => {
    render(MetricsPanel, { props: { ...base, status: 'processing', srtFound: 2 } });
    expect(screen.getByTestId('found-breakdown')).toHaveTextContent('2 SRT');
    expect(screen.getByTestId('found-breakdown')).not.toHaveTextContent('MKV');
  });

  it('shows Already Exists and Sources Deleted once the run is done', () => {
    render(MetricsPanel, {
      props: { ...base, status: 'done', filesSkippedExisting: 2, sourcesDeleted: 3 }
    });
    expect(screen.getByTestId('existing-metric')).toHaveTextContent('2');
    expect(screen.getByTestId('deleted-metric')).toHaveTextContent('3');
  });

  it('hides Sources Deleted when nothing was deleted', () => {
    render(MetricsPanel, { props: { ...base, status: 'done' } });
    expect(screen.queryByTestId('deleted-metric')).not.toBeInTheDocument();
  });

  it('renders while idle', () => {
    render(MetricsPanel, { props: { ...base, totalFiles: 0, filesProcessed: 0, status: 'idle' } });
    expect(screen.getByText('Files Found')).toBeInTheDocument();
    expect(screen.queryByTestId('found-breakdown')).not.toBeInTheDocument();
  });
});
