import { describe, it, expect, vi, beforeEach } from 'vitest';
import '@testing-library/jest-dom/vitest';
import { render, screen, fireEvent, waitFor } from '@testing-library/svelte';
import { invoke, Channel } from '@tauri-apps/api/core';
import { open } from '@tauri-apps/plugin-dialog';

import Page from './+page.svelte';
import { config } from '#lib/stores/config.svelte.ts';
import { resetPipeline, pipeline } from '#lib/stores/pipeline.svelte.ts';
import type { IpcPayloadData } from '#lib/types/ipc.ts';

vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn().mockImplementation((cmd) => {
    if (cmd === 'get_directory_stats') {
      return Promise.resolve({
        exists: true,
        fileCount: 0,
        totalSizeBytes: 0,
        mkvCount: 0,
        srtCount: 0,
        files: []
      });
    }
    return Promise.resolve({});
  }),
  Channel: class MockChannel<T> {
    onmessage: ((message: T) => void) | undefined;
    constructor() {}
  }
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn().mockResolvedValue(() => {})
}));

vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: vi.fn().mockReturnValue({
    setProgressBar: vi.fn()
  }),
  ProgressBarStatus: {
    None: 'none',
    Normal: 'normal'
  }
}));

vi.mock('@tauri-apps/api/webview', () => ({
  getCurrentWebview: vi.fn().mockReturnValue({
    onDragDropEvent: vi.fn().mockResolvedValue(() => {})
  })
}));

vi.mock('@tauri-apps/plugin-dialog', () => ({
  open: vi.fn().mockResolvedValue(null)
}));

vi.mock('@tauri-apps/plugin-notification', () => ({
  sendNotification: vi.fn().mockResolvedValue(null)
}));

const counts = () => ({
  found: 0,
  succeeded: 0,
  failed: 0,
  skipped: 0,
  skippedExisting: 0,
  noTracks: 0,
  notStarted: 0
});

/** A complete run summary as the backend returns it. */
const summary = (seconds: number, succeeded: number) => ({
  successFile: '',
  failureFile: '',
  seconds,
  milliseconds: 0,
  folderStatuses: {},
  succeededFiles: succeeded,
  failedFiles: 0,
  skippedFiles: 0,
  skippedExisting: 0,
  noTracksFiles: 0,
  notStartedFiles: 0,
  sourceDeleted: 0,
  cancelled: false,
  embedded: counts(),
  loose: counts()
});

describe('+page.svelte', () => {
  beforeEach(() => {
    config.input_directories = [];
    config.conversion_mode = 'embedded';
    config.collision_policy = 'skip';
    config.delete_source_srt = true;
    resetPipeline();
    vi.clearAllMocks();
  });

  it('renders the header and main layout', () => {
    render(Page);
    expect(screen.getByText('MKV Subtitle Extractor Converter')).toBeInTheDocument();
    expect(
      screen.getByText('Batch-convert embedded and loose subtitles to ASS format')
    ).toBeInTheDocument();
    expect(screen.getByText('Start Conversion')).toBeInTheDocument();
  });

  it('Start Conversion is disabled when queue is empty', () => {
    render(Page);
    const startBtn = screen.getByText('Start Conversion');
    expect(startBtn.closest('button')).toBeDisabled();
  });

  it('Start Conversion is enabled when queue has items', async () => {
    config.input_directories = ['/path/to/movies'];
    render(Page);

    const startBtn = screen.getByText('Start Conversion');
    expect(startBtn.closest('button')).not.toBeDisabled();
  });

  it('passes the conversion options to the backend', async () => {
    config.input_directories = ['/path/to/movies'];
    config.conversion_mode = 'both';
    config.collision_policy = 'keepBoth';
    config.delete_source_srt = false;
    render(Page);

    vi.mocked(invoke).mockResolvedValueOnce(summary(1, 1));
    await fireEvent.click(screen.getByText('Start Conversion'));

    expect(invoke).toHaveBeenCalledWith(
      'process_mkv_directory',
      expect.objectContaining({
        mode: 'both',
        collision: 'keepBoth',
        deleteSourceSrt: false
      })
    );
  });

  it('warns about permanent deletion only when loose sources will be deleted', async () => {
    config.input_directories = ['/path/to/movies'];
    config.conversion_mode = 'loose';
    config.delete_source_srt = true;
    const { unmount } = render(Page);
    expect(screen.getByRole('note')).toHaveTextContent('permanently deleted');
    expect(screen.getByText('Start Conversion').closest('button')).toHaveAttribute(
      'title',
      expect.stringContaining('permanently delete')
    );
    unmount();

    config.conversion_mode = 'embedded';
    render(Page);
    expect(screen.queryByRole('note')).not.toBeInTheDocument();
    expect(screen.getByText('Start Conversion').closest('button')).not.toHaveAttribute(
      'title',
      expect.stringContaining('permanently delete')
    );
  });

  it('clicking Start Conversion invokes process_mkv_directory', async () => {
    config.input_directories = ['/path/to/movies'];
    render(Page);

    // Setup invoke mock to return a valid finished payload
    vi.mocked(invoke).mockResolvedValueOnce({
      ...summary(1, 1)
    });

    const startBtn = screen.getByText('Start Conversion');
    await fireEvent.click(startBtn);

    expect(invoke).toHaveBeenCalledWith(
      'process_mkv_directory',
      expect.objectContaining({
        paths: ['/path/to/movies']
      })
    );
  });

  it('renders Stop button when processing and aborts when clicked', async () => {
    config.input_directories = ['/path/to/movies'];
    pipeline.status = 'processing';

    render(Page);

    const stopBtn = screen.getByText(/Stop/i);
    expect(stopBtn).toBeInTheDocument();

    await fireEvent.click(stopBtn);
    expect(invoke).toHaveBeenCalledWith('abort_mkv_directory_processing');
  });

  it('opens dialog when Add Folder shortcut or icon is clicked', async () => {
    // We cannot easily test the shortcut without complex event mocking that Svelte captures on window,
    // but we can test the effect by mocking open dialog if we could click the button,
    // wait, there is no direct Add Folder button on +page.svelte, it's inside DirectoryQueue
    // let's simulate open being called inside DirectoryQueue by rendering it implicitly
    render(Page);

    vi.mocked(open).mockResolvedValueOnce('/test/folder');

    const addFolderBtn = screen.getByText('Add Folder');
    await fireEvent.click(addFolderBtn);

    expect(open).toHaveBeenCalledWith({ directory: true, multiple: true });

    await waitFor(() => {
      expect(config.input_directories).toContain('/test/folder');
    });
  });

  it('opens About modal when About button is clicked', async () => {
    render(Page);
    const aboutBtn = screen.getByTitle('About (F1)');
    await fireEvent.click(aboutBtn);

    expect(screen.getByText('About')).toBeInTheDocument();
    expect(screen.getAllByText('MKV Subtitle Extractor Converter')).toHaveLength(2);
  });

  it('opens Clear History modal and invokes clear command on confirm', async () => {
    render(Page);
    const clearBtn = screen.getByTitle('Clear Processing History');
    await fireEvent.click(clearBtn);

    expect(screen.getByText('Clear Processing History')).toBeInTheDocument();

    // Check that we can confirm the modal
    const confirmBtn = screen.getByText('Clear History');
    await fireEvent.click(confirmBtn);

    expect(invoke).toHaveBeenCalledWith('clear_processing_history');
  });

  it('handles IPC events from channel correctly', async () => {
    config.input_directories = ['/path'];
    let capturedChannel: Channel<IpcPayloadData> | undefined;

    vi.mocked(invoke).mockImplementation((cmd, args) => {
      if (cmd === 'get_directory_stats') {
        return Promise.resolve({
          exists: true,
          fileCount: 0,
          totalSizeBytes: 0,
          mkvCount: 0,
          srtCount: 0,
          files: []
        });
      }
      if (cmd === 'process_mkv_directory') {
        capturedChannel = (args as { onProgress: Channel<IpcPayloadData> }).onProgress;
        return Promise.resolve({
          ...summary(0, 0)
        });
      }
      return Promise.resolve({});
    });

    render(Page);

    const startBtn = screen.getByText('Start Conversion');
    await fireEvent.click(startBtn);

    expect(capturedChannel).toBeDefined();

    // Trigger IPC events
    capturedChannel?.onmessage?.({
      type: 'startedScanned',
      payload: { totalCount: 1, folderCounts: {}, mkvCount: 1, srtCount: 0 }
    });
    capturedChannel?.onmessage?.({
      type: 'fileProcessed',
      payload: { processed: 1, converted: 1, rootDirectory: '/path', fileCompleted: 'test.mkv' }
    });
    capturedChannel?.onmessage?.({
      type: 'folderStatusUpdate',
      payload: { folder: '/path', status: 'completed' }
    });
    capturedChannel?.onmessage?.({ type: 'cancelled', payload: 'user aborted' });

    expect(pipeline.status).toBe('cancelled');
  });
});
