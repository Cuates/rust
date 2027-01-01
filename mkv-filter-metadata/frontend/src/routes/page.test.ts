import '@testing-library/jest-dom/vitest';
import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { render, waitFor, fireEvent, screen } from '@testing-library/svelte';
import { mockIPC } from '@tauri-apps/api/mocks';
import { TAURI_COMMANDS } from '../lib/constants';
import Page from './+page.svelte';
import { config, configState } from '../lib/stores/config.svelte';
import { pipeline } from '../lib/stores/pipeline.svelte';
import { shortcuts } from '../lib/stores/shortcuts.svelte';
import { toastState } from '../lib/stores/toast.svelte';
import { filterCommands } from '../lib/stores/commands.svelte';
import { sendNotification } from '@tauri-apps/plugin-notification';
import { UI_STRINGS } from '#lib/constants.ts';

type MockEventPayload =
  string | number | boolean | string[] | Record<string, string | number | boolean | string[]>;
type MockEventHandler = (eventData?: { payload?: MockEventPayload }) => void;

const { eventHandlers, windowHandlers, unlistenSpies, historyNoticeMock } = vi.hoisted(() => {
  return {
    unlistenSpies: [] as Array<() => void>,
    historyNoticeMock: { value: null as string | null },
    eventHandlers: {} as Record<string, MockEventHandler>,
    windowHandlers: {
      onCloseRequested: null as ((event: { preventDefault: () => void }) => void) | null,
      setProgressBar: vi.fn().mockResolvedValue(undefined),
      destroy: vi.fn()
    }
  };
});

vi.mock('@tauri-apps/api/window', () => ({
  getCurrentWindow: vi.fn(() => ({
    onCloseRequested: vi.fn((cb) => {
      windowHandlers.onCloseRequested = cb;
      return Promise.resolve(vi.fn());
    }),
    listen: vi.fn(() => Promise.resolve(vi.fn())),
    setProgressBar: windowHandlers.setProgressBar,
    destroy: windowHandlers.destroy
  }))
}));

vi.mock('@tauri-apps/api/event', () => ({
  listen: vi.fn((event, handler) => {
    eventHandlers[event] = handler;
    const unlisten = vi.fn();
    unlistenSpies.push(unlisten);
    return Promise.resolve(unlisten);
  })
}));

vi.mock('@tauri-apps/plugin-notification', () => ({
  isPermissionGranted: vi.fn().mockResolvedValue(false),
  requestPermission: vi.fn().mockResolvedValue('granted'),
  sendNotification: vi.fn()
}));

describe('Main Page (+page.svelte)', () => {
  beforeEach(() => {
    // Reset stores
    config.input_directories = [];
    config.notifications = true; // Test notification branch
    pipeline.processingActive = false;
    pipeline.isAborting = false;
    pipeline.hasProcessClicked = false;
    pipeline.directoryStats = {};
    shortcuts.startPipeline = 'Ctrl+Enter';
    shortcuts.abortPipeline = 'Escape';

    mockIPC((cmd, args) => {
      if (cmd === TAURI_COMMANDS.GET_ENCODER_CAPABILITIES) {
        return { nvenc: true, amf: false, qsv: false, videotoolbox: false };
      }
      if (cmd === TAURI_COMMANDS.GET_SIDECAR_VERSION) {
        if ((args as Record<string, string>).binaryName === 'ffmpeg') return '1.0.0';
        throw new Error('Not found'); // test catch block
      }
      if (cmd === TAURI_COMMANDS.GET_DIRECTORY_STATS) {
        const dir = (args as Record<string, string>).dirPath;
        if (dir === '/mock/error') {
          throw new Error('Stats error');
        }
        if (dir === '/mock/missing') {
          return {
            exists: false,
            file_count: 0,
            total_size_bytes: 0,
            files: [],
            history_skipped_count: 0,
            history_skipped_bytes: 0
          };
        }
        if (dir === '/mock/empty') {
          return {
            exists: true,
            file_count: 0,
            total_size_bytes: 0,
            files: [],
            history_skipped_count: 0,
            history_skipped_bytes: 0
          };
        }
        return {
          exists: true,
          file_count: 5,
          total_size_bytes: 1000,
          files: [],
          history_skipped_count: 0,
          history_skipped_bytes: 0
        };
      }
      if (cmd === TAURI_COMMANDS.PROCESS_VIDEO_PIPELINE) {
        const payload = (args as { payload: { input_directories: string[] } }).payload;
        if (payload && payload.input_directories.includes('/mock/error-strict')) {
          throw new Error('Strict Type Error Message');
        }
        const dirs = payload?.input_directories ?? [];
        const failedAndSkipped = dirs.includes('/mock/failed-and-skipped');
        const failedFiles =
          dirs.includes('/mock/partial-failure') || failedAndSkipped
            ? 1
            : dirs.includes('/mock/all-failed')
              ? 2
              : 0;
        return {
          message: 'Success',
          original_size_bytes: 2000,
          output_size_bytes: 1000,
          skipped_files: failedAndSkipped ? 1 : 0,
          successful_files: dirs.includes('/mock/all-failed') || failedAndSkipped ? 0 : 2,
          failed_files: failedFiles
        };
      }
      if (cmd === TAURI_COMMANDS.TAKE_HISTORY_NOTICE) {
        return historyNoticeMock.value;
      }
      if (cmd === TAURI_COMMANDS.ABORT_VIDEO_PIPELINE) {
        if (config.crf === 98) throw new Error('Abort Error');
        return null;
      }
      if (cmd === TAURI_COMMANDS.CLEAR_PROCESSING_HISTORY) {
        if (config.crf === 99) throw new Error('DB Error'); // Mock error state based on crf
        return null;
      }
      return null;
    });
  });

  afterEach(() => {
    // Don't call clearMocks() as it destroys window.__TAURI_INTERNALS__ causing async leaks to fail
    vi.clearAllMocks();
  });

  it('renders without crashing', async () => {
    const { container } = render(Page);
    await waitFor(() => {
      expect(container).toBeInTheDocument();
    });
  });

  it('changes the theme from the header selector', async () => {
    const { getByRole } = render(Page);
    for (const [label, value] of [
      ['Light theme', 'light'],
      ['System theme', 'system'],
      ['Dark theme', 'dark']
    ] as const) {
      await fireEvent.click(getByRole('radio', { name: label }));
      expect(config.theme).toBe(value);
      expect(getByRole('radio', { name: label })).toHaveAttribute('aria-checked', 'true');
    }
  });

  it('handles executePipeline with no directories', async () => {
    const { getByText } = render(Page);
    await waitFor(() => expect(getByText('Start Processing')).toBeInTheDocument());
    await fireEvent.click(getByText('Start Processing'));
    // Should add a warning toast to the store
    await waitFor(() =>
      expect(
        toastState.toasts.some((t) =>
          t.message.includes('Please add at least one target directory')
        )
      ).toBe(true)
    );
  });

  it('shows the history notice from the backend as a warning toast', async () => {
    historyNoticeMock.value = 'History was damaged and replaced';
    render(Page);
    await waitFor(() =>
      expect(
        toastState.toasts.some(
          (t) => t.type === 'warning' && t.message.includes('History was damaged')
        )
      ).toBe(true)
    );
    historyNoticeMock.value = null;
  });

  it('handles abortPipeline', async () => {
    const { getByText } = render(Page);
    await waitFor(() => expect(getByText('Start Processing')).toBeInTheDocument());

    // Force active state to reveal abort button
    pipeline.processingActive = true;

    await waitFor(() =>
      expect(getByText((content) => content.includes('Stop Execution'))).toBeInTheDocument()
    );
    await fireEvent.click(getByText((content) => content.includes('Stop Execution')));

    await waitFor(() => {
      expect(toastState.toasts.some((t) => t.message.includes('Halt instruction issued'))).toBe(
        true
      );
    });
  });

  it('waits for the run to clean up before destroying the window on close', async () => {
    render(Page);
    await waitFor(() => expect(windowHandlers.onCloseRequested).not.toBeNull());
    pipeline.processingActive = true;

    const preventDefault = vi.fn();
    windowHandlers.onCloseRequested?.({ preventDefault });
    expect(preventDefault).toHaveBeenCalled();

    await waitFor(() =>
      expect(toastState.toasts.some((t) => t.message.includes('Aborting execution'))).toBe(true)
    );
    await new Promise((r) => setTimeout(r, 150));
    expect(windowHandlers.destroy).not.toHaveBeenCalled();

    pipeline.processingActive = false;
    await waitFor(() => expect(windowHandlers.destroy).toHaveBeenCalled());
  });

  it('handles keyboard shortcuts for pipeline', async () => {
    toastState.toasts = [];
    config.input_directories = ['/mock/dir'];
    render(Page);

    await waitFor(() => expect(pipeline.processingActive).toBe(false));

    // Test start pipeline
    await fireEvent.keyDown(window, { key: 'Enter', ctrlKey: true });

    await waitFor(() => {
      expect(pipeline.hasProcessClicked).toBe(true);
    });

    // Test abort pipeline
    pipeline.processingActive = true;
    await fireEvent.keyDown(window, { key: 'Escape' });

    // A stray key press only asks; the job stops after the user confirms.
    const stopButton = await screen.findByRole('button', { name: 'Stop' });
    expect(toastState.toasts.some((t) => t.message.includes('Halt instruction issued'))).toBe(
      false
    );
    await fireEvent.click(stopButton);

    await waitFor(() => {
      expect(toastState.toasts.some((t) => t.message.includes('Halt instruction issued'))).toBe(
        true
      );
    });
  });

  it('keeps running when the stop confirmation is cancelled', async () => {
    toastState.toasts = [];
    render(Page);
    await waitFor(() => expect(pipeline.processingActive).toBe(false));
    pipeline.processingActive = true;

    await fireEvent.keyDown(window, { key: 'Escape' });
    const keepButton = await screen.findByRole('button', { name: 'Keep Running' });
    await fireEvent.click(keepButton);

    await new Promise((r) => setTimeout(r, 50));
    expect(toastState.toasts.some((t) => t.message.includes('Halt instruction issued'))).toBe(
      false
    );
    expect(pipeline.processingActive).toBe(true);
  });

  it('handles clearHistory execution and errors', async () => {
    const { getByRole, getByText } = render(Page);

    // Wait for $effect to register commands
    await new Promise((r) => setTimeout(r, 50));

    // Trigger modal via command
    const allCmds = filterCommands('');
    const clearCmd = allCmds.find((c) => c.id === 'clear-history');
    if (clearCmd && clearCmd.action) clearCmd.action();

    await waitFor(() =>
      expect(
        getByText((content) =>
          content.includes(UI_STRINGS.CLEAR_HISTORY_CONFIRMATION.split('\n')[0])
        )
      ).toBeInTheDocument()
    );

    // Click Cancel first
    const cancelBtn = getByText('Cancel');
    await fireEvent.click(cancelBtn);

    // Trigger modal again
    if (clearCmd && clearCmd.action) clearCmd.action();
    await waitFor(() =>
      expect(
        getByText((content) =>
          content.includes(UI_STRINGS.CLEAR_HISTORY_CONFIRMATION.split('\n')[0])
        )
      ).toBeInTheDocument()
    );

    // Click confirm
    const confirmBtn = getByRole('button', { name: /Clear History/i });
    await fireEvent.click(confirmBtn);

    await waitFor(() =>
      expect(
        toastState.toasts.some((t) =>
          t.message.includes('Processing history cleared successfully.')
        )
      ).toBe(true)
    );
  });

  it('handles window close request during processing', async () => {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    let closeCallback: ((arg: { preventDefault: () => void }) => Promise<void>) | null = null;
    // @ts-expect-error mocking tauri
    getCurrentWindow.mockImplementation(() => ({
      onCloseRequested: vi.fn((cb) => {
        closeCallback = cb;
        return Promise.resolve(vi.fn());
      }),
      listen: vi.fn(() => Promise.resolve(vi.fn())),
      setProgressBar: windowHandlers.setProgressBar,
      destroy: windowHandlers.destroy
    }));

    render(Page);
    await waitFor(() => expect(closeCallback).not.toBeNull());

    pipeline.processingActive = true;

    // Trigger close callback
    const preventDefault = vi.fn();
    await closeCallback!({ preventDefault });

    expect(preventDefault).toHaveBeenCalled();
  });

  it('handles various Tauri events successfully', async () => {
    render(Page);
    // Wait for mount to finish registering events
    await new Promise((r) => setTimeout(r, 50));

    expect(eventHandlers['process-log']).toBeDefined();

    if (eventHandlers['process-log'])
      eventHandlers['process-log']({ payload: ['Test Log Message'] });
    if (eventHandlers['process-progress'])
      eventHandlers['process-progress']({ payload: { scan_total: 10 } });

    if (eventHandlers['process-progress'])
      eventHandlers['process-progress']({
        payload: {
          file_completed: 'file1.mkv',
          root_directory: '/mock/dir',
          success: false,
          intra_progress: 50,
          file_path: '/mock/dir/file2.mkv',
          total_files: 10,
          active_directory: '/mock/dir'
        }
      });

    if (eventHandlers['large-batch-warning'])
      eventHandlers['large-batch-warning']({ payload: 5000 });
    if (eventHandlers['db-init-failed']) eventHandlers['db-init-failed']({ payload: 'Disk full' });

    if (eventHandlers['resource-throttle'])
      eventHandlers['resource-throttle']({
        payload: { throttled: true, cpu_percent: 99, available_memory_percent: 1 }
      });
    if (eventHandlers['resource-throttle'])
      eventHandlers['resource-throttle']({
        payload: { throttled: false, cpu_percent: 50, available_memory_percent: 20 }
      });

    if (eventHandlers['tauri://drag-enter']) eventHandlers['tauri://drag-enter']();
    if (eventHandlers['tauri://drag-leave']) eventHandlers['tauri://drag-leave']();
    if (eventHandlers['tauri://drag-drop'])
      eventHandlers['tauri://drag-drop']({ payload: { paths: ['/mock/drag/dir'] } });

    await waitFor(() => {
      expect(pipeline.totalFilesCount).toBe(10);
    });
  });

  it('handles component lifecycle effects (progress bar and dir checks)', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});

    if (!window.__TAURI_INTERNALS__) window.__TAURI_INTERNALS__ = {};
    window.__TAURI_INTERNALS__.metadata = {};

    configState.isLoaded = true;
    config.input_directories = ['/mock/valid', '/mock/error'];

    render(Page);
    await new Promise((r) => setTimeout(r, 50));

    const allCmds = filterCommands('');
    const startCmd = allCmds.find((c) => c.id === 'start-pipeline');
    const stopCmd = allCmds.find((c) => c.id === 'stop-pipeline');
    const clearCmd = allCmds.find((c) => c.id === 'clear-history');
    const aboutCmd = allCmds.find((c) => c.id === 'toggle-about');

    if (startCmd && startCmd.enabled) startCmd.enabled();
    if (stopCmd && stopCmd.enabled) stopCmd.enabled();
    if (clearCmd && clearCmd.enabled) clearCmd.enabled();
    if (aboutCmd && aboutCmd.enabled) aboutCmd.enabled();

    // We only trigger actions that don't block the test
    if (aboutCmd && aboutCmd.action) aboutCmd.action();
    if (clearCmd && clearCmd.action) clearCmd.action();

    // Simulate pipeline processing to trigger progress bar effect
    pipeline.totalFilesCount = 10;
    pipeline.processingActive = true;
    pipeline.completedFilesCount = 5; // 50%

    await waitFor(() => {
      expect(windowHandlers.setProgressBar).toHaveBeenCalled();
    });

    pipeline.completedFilesCount = 10; // 100%
    await waitFor(() => {
      expect(windowHandlers.setProgressBar).toHaveBeenCalledWith({ status: 'none' });
    });

    pipeline.processingActive = false;
    consoleError.mockRestore();
  });

  it('handles executePipeline successfully and triggers notification', async () => {
    config.input_directories = ['/mock/dir'];
    config.notifications = true;

    const { getByText } = render(Page);
    const btn = getByText('Start Processing');
    await fireEvent.click(btn);

    await waitFor(() => expect(pipeline.processingActive).toBe(true));
    await waitFor(() => expect(pipeline.processingActive).toBe(false));
    await waitFor(() => expect(getByText('Start Processing')).toBeInTheDocument());

    // Check if notification was sent
    await new Promise((r) => setTimeout(r, 50));
    await waitFor(() => expect(sendNotification).toHaveBeenCalled());
  });

  it('leaves the processing state when the session log cannot start', async () => {
    toastState.toasts = [];
    mockIPC((cmd) => {
      if (cmd === TAURI_COMMANDS.INITIALIZE_SESSION_LOG) throw new Error('disk full');
      if (cmd === TAURI_COMMANDS.GET_DIRECTORY_STATS) {
        return {
          exists: true,
          file_count: 1,
          total_size_bytes: 1,
          files: [],
          history_skipped_count: 0,
          history_skipped_bytes: 0
        };
      }
      return null;
    });
    config.input_directories = ['/mock/dir'];

    const { getByText } = render(Page);
    await fireEvent.click(getByText('Start Processing'));

    await waitFor(() =>
      expect(
        toastState.toasts.some(
          (t) => t.type === 'error' && t.message.includes('Could not start the session log')
        )
      ).toBe(true)
    );
    expect(pipeline.processingActive).toBe(false);
  });

  it('reports a partial failure with a warning toast and counts only successes', async () => {
    toastState.toasts = [];
    config.input_directories = ['/mock/partial-failure'];

    const { getByText } = render(Page);
    await fireEvent.click(getByText('Start Processing'));

    await waitFor(() =>
      expect(
        toastState.toasts.some(
          (t) => t.type === 'warning' && t.message.includes('Pipeline finished with failed files')
        )
      ).toBe(true)
    );
    expect(toastState.toasts.some((t) => t.message.includes('execution complete'))).toBe(false);
    expect(pipeline.lastRunSummary?.filesProcessed).toBe(2);
  });

  it('reports an error toast when every file failed', async () => {
    config.input_directories = ['/mock/all-failed'];

    const { getByText } = render(Page);
    await fireEvent.click(getByText('Start Processing'));

    await waitFor(() =>
      expect(
        toastState.toasts.some((t) => t.type === 'error' && t.message.includes('every file failed'))
      ).toBe(true)
    );
    expect(pipeline.lastRunSummary?.filesProcessed).toBe(0);
  });

  it('does not say every file failed when some files were skipped', async () => {
    toastState.toasts = [];
    config.input_directories = ['/mock/failed-and-skipped'];

    const { getByText } = render(Page);
    await fireEvent.click(getByText('Start Processing'));

    await waitFor(() =>
      expect(
        toastState.toasts.some(
          (t) => t.type === 'warning' && t.message.includes('Pipeline finished with failed files')
        )
      ).toBe(true)
    );
    expect(toastState.toasts.some((t) => t.message.includes('every file failed'))).toBe(false);
  });

  it('handles executePipeline rejection with strict error parsing', async () => {
    config.input_directories = ['/mock/error-strict'];

    const { getByText } = render(Page);
    const btn = getByText('Start Processing');
    await fireEvent.click(btn);

    await waitFor(() => {
      expect(toastState.toasts.some((t) => t.message.includes('Strict Type Error Message'))).toBe(
        true
      );
    });
  });

  it('handles keyboard shortcuts globally and pointer events', async () => {
    render(Page);

    // Simulate pointer move and up
    await fireEvent.pointerMove(window);
    await fireEvent.pointerUp(window);

    // Simulate keydowns
    await fireEvent.keyDown(window, { key: 'a', ctrlKey: true });
    await fireEvent.keyDown(window, { key: 'Escape' });

    // Keydown on input should return early
    const input = document.createElement('input');
    document.body.appendChild(input);
    input.focus();
    await fireEvent.keyDown(input, { key: 'Enter', ctrlKey: true });
    document.body.removeChild(input);

    // Spacebar key
    await fireEvent.keyDown(window, { key: ' ' });

    // Shift, Alt, Meta keys
    await fireEvent.keyDown(window, { key: 'b', shiftKey: true, altKey: true });
  });

  it('handles drag and drop events', async () => {
    render(Page);
    await new Promise((r) => setTimeout(r, 50));

    const dragEnter = eventHandlers['tauri://drag-enter'];
    const dragDrop = eventHandlers['tauri://drag-drop'];
    const dragLeave = eventHandlers['tauri://drag-leave'];

    expect(dragEnter).toBeDefined();

    if (dragEnter) dragEnter({ payload: { paths: ['/mock/drag'] } });
    if (dragDrop) dragDrop({ payload: { paths: ['/mock/drop'] } });
    if (dragLeave) dragLeave({ payload: {} });
  });

  it('handles UI interactions and commands', async () => {
    const { getByRole, getByText } = render(Page);
    // Command palette button (navbar)
    const cmdPaletteBtn = getByRole('button', { name: /Open command palette/i });
    await fireEvent.click(cmdPaletteBtn);

    // About application button (navbar)
    const aboutBtn = getByRole('button', { name: /About Application/i });
    await fireEvent.click(aboutBtn);

    // About modal close button
    const closeAboutBtn = getByText('Close');
    await fireEvent.click(closeAboutBtn);

    // Trigger start-pipeline and stop-pipeline commands via action
    const allCmds = filterCommands('');
    const startCmd = allCmds.find((c) => c.id === 'start-pipeline');
    if (startCmd && startCmd.action) startCmd.action();

    const stopCmd = allCmds.find((c) => c.id === 'stop-pipeline');
    if (stopCmd && stopCmd.action) stopCmd.action();

    // Trigger pipeline progress with a matching subdir
    pipeline.directoryStatuses['/mock/dir'] = 'pending';
    config.input_directories = ['/mock/dir'];

    const progressHandler = eventHandlers['pipeline-progress'];
    if (progressHandler) {
      progressHandler({
        payload: {
          directory: '/mock/dir/subdir',
          completed_files: 1,
          total_files: 10,
          current_file: 'test.mkv'
        }
      });
    }
  });
  it('handles initialization errors', async () => {
    // Clear global state leaked from previous tests while preserving mock IPC
    if (window.__TAURI_INTERNALS__) {
      delete window.__TAURI_INTERNALS__.metadata;
    }

    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    // @ts-expect-error mocking tauri
    getCurrentWindow.mockImplementation(() => {
      throw new Error('Test Init Error');
    });

    render(Page);

    await waitFor(() => {
      expect(consoleError).toHaveBeenCalledWith('Failed to initialize page:', expect.any(Error));
    });

    consoleError.mockRestore();

    // Restore the mock to prevent leaking to other tests
    // @ts-expect-error mocking
    getCurrentWindow.mockImplementation(() => ({
      onCloseRequested: vi.fn((cb) => {
        windowHandlers.onCloseRequested = cb;
        return Promise.resolve(vi.fn());
      }),
      listen: vi.fn(() => Promise.resolve(vi.fn())),
      setProgressBar: windowHandlers.setProgressBar,
      destroy: windowHandlers.destroy
    }));
  });

  it('handles missing directories on startup', async () => {
    configState.isLoaded = true;
    config.input_directories = ['/mock/missing'];
    render(Page);
    await waitFor(() => {
      expect(config.input_directories.length).toBe(0);
      expect(toastState.toasts.some((t) => t.message.includes('Removed 1 stale'))).toBe(true);
    });
  });

  it('handles GET_ENCODER_CAPABILITIES failure', async () => {
    mockIPC((cmd) => {
      if (cmd === TAURI_COMMANDS.GET_ENCODER_CAPABILITIES) throw new Error('API failure');
      return null;
    });
    render(Page);
    await new Promise((r) => setTimeout(r, 100));
  });

  it('handles directory statues during process progress', async () => {
    render(Page);
    await new Promise((r) => setTimeout(r, 50));
    pipeline.directoryStats['/mock/dir'] = {
      file_count: 1,
      exists: true,
      total_size_bytes: 0,
      files: [],
      history_skipped_bytes: 0,
      history_skipped_count: 0
    };
    pipeline.directoryStatuses['/mock/dir'] = 'pending';
    config.input_directories = ['/mock/dir'];

    // Taking a slot alone does not make the folder processing
    if (eventHandlers['process-progress']) {
      eventHandlers['process-progress']({
        payload: { active_directory: '/mock/dir' }
      });
    }
    expect(pipeline.directoryStatuses['/mock/dir']).toBe('pending');

    // file_started makes it processing
    if (eventHandlers['process-progress']) {
      eventHandlers['process-progress']({
        payload: {
          file_started: '/mock/dir/file1.mkv',
          current_filename: 'file1.mkv',
          root_directory: '/mock/dir'
        }
      });
    }
    expect(pipeline.directoryStatuses['/mock/dir']).toBe('processing');
    expect(pipeline.hasActiveFile('/mock/dir')).toBe(true);

    // 243: file_completed makes it done
    if (eventHandlers['process-progress']) {
      eventHandlers['process-progress']({
        payload: { file_completed: '/mock/dir/file1.mkv', root_directory: '/mock/dir' }
      });
    }
    expect(pipeline.directoryStatuses['/mock/dir']).toBe('done');
    expect(pipeline.hasActiveFile('/mock/dir')).toBe(false);
  });

  it('tracks same-named files of two folders by full path', async () => {
    render(Page);
    await new Promise((r) => setTimeout(r, 50));
    config.input_directories = ['/a', '/b'];
    pipeline.directoryStatuses['/a'] = 'pending';
    pipeline.directoryStatuses['/b'] = 'pending';
    const send = (payload: Record<string, string | number | boolean>) =>
      eventHandlers['process-progress']({ payload });

    send({ file_started: '/a/E15.mkv', current_filename: 'E15.mkv', root_directory: '/a' });
    send({ intra_progress: 40, file_path: '/a/E15.mkv' });
    expect(pipeline.hasActiveFile('/a')).toBe(true);
    expect(pipeline.hasActiveFile('/b')).toBe(false);
    expect(pipeline.directoryStatuses['/b']).toBe('pending');

    send({ file_started: '/b/E15.mkv', current_filename: 'E15.mkv', root_directory: '/b' });
    send({ intra_progress: 70, file_path: '/b/E15.mkv' });
    expect(pipeline.activeFiles).toEqual({ '/a/E15.mkv': 40, '/b/E15.mkv': 70 });

    // Finishing one does not touch the same-named file of the other folder
    send({ file_completed: '/a/E15.mkv', root_directory: '/a', success: true });
    expect(pipeline.activeFiles).toEqual({ '/b/E15.mkv': 70 });
    expect(pipeline.hasActiveFile('/a')).toBe(false);
    expect(pipeline.hasActiveFile('/b')).toBe(true);

    // A late progress event of a finished file is ignored
    send({ intra_progress: 99, file_path: '/a/E15.mkv' });
    expect(pipeline.activeFiles).toEqual({ '/b/E15.mkv': 70 });
  });

  it('handles GET_DIRECTORY_STATS throwing during executePipeline', async () => {
    const consoleError = vi.spyOn(console, 'error').mockImplementation(() => {});
    // Start with a valid directory so the initial check sets initialDirCheckDone to true
    config.input_directories = ['/mock/dir'];
    const { getByText } = render(Page);
    await new Promise((r) => setTimeout(r, 50));

    // Now change it to the error directory, which will bypass the check
    config.input_directories = ['/mock/error'];
    await new Promise((r) => setTimeout(r, 50));

    await fireEvent.click(getByText('Start Processing'));
    await waitFor(() => {
      // Check if it was caught and fallback was used
      expect(pipeline.directoryStats['/mock/error']).toBeDefined();
      expect(pipeline.directoryStats['/mock/error'].exists).toBe(false);
    });
    await waitFor(() => expect(pipeline.processingActive).toBe(false));
    consoleError.mockRestore();
  });

  it('handles empty directory making it skipped during executePipeline', async () => {
    config.input_directories = ['/mock/empty'];
    const { getByText } = render(Page);
    await fireEvent.click(getByText('Start Processing'));
    await waitFor(() => {
      expect(pipeline.directoryStatuses['/mock/empty']).toBe('skipped');
    });
  });

  it('handles notification throwing during executePipeline', async () => {
    const consoleWarn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    // 457
    const { requestPermission } = await import('@tauri-apps/plugin-notification');
    // @ts-expect-error mocking
    requestPermission.mockRejectedValueOnce(new Error('Permission error'));

    config.input_directories = ['/mock/dir'];
    config.notifications = true;
    const { getByText } = render(Page);
    await fireEvent.click(getByText('Start Processing'));
    await waitFor(() => expect(pipeline.processingActive).toBe(false));
    consoleWarn.mockRestore();
  });

  it('handles directory cleanup to done in finally block', async () => {
    config.input_directories = ['/mock/dir'];
    const { getByText } = render(Page);
    await new Promise((r) => setTimeout(r, 50));

    await fireEvent.click(getByText('Start Processing'));

    // Simulate process events that set totalFilesCount during execution
    const processProgress = eventHandlers['process-progress'];
    if (processProgress) processProgress({ payload: { scan_total: 10 } });

    // It succeeds, completedFilesCount becomes totalFilesCount, and it sets 'done'
    await waitFor(() => expect(pipeline.directoryStatuses['/mock/dir']).toBe('done'));
    await waitFor(() => expect(pipeline.processingActive).toBe(false));
  });

  it('removes every listener even when the page is left during start-up', async () => {
    unlistenSpies.length = 0;
    const { unmount } = render(Page);
    unmount(); // leave before the start-up awaits have finished

    await waitFor(() => expect(unlistenSpies.length).toBeGreaterThan(0));
    await new Promise((r) => setTimeout(r, 200));
    for (const unlisten of unlistenSpies) {
      expect(unlisten).toHaveBeenCalled();
    }
  });

  it('takes the file total from the scan event, not from log text', async () => {
    render(Page);
    await waitFor(() => expect(eventHandlers['process-progress']).toBeDefined());

    eventHandlers['process-log']({ payload: ['Scanned file total: 99'] });
    expect(pipeline.totalFilesCount).not.toBe(99);

    eventHandlers['process-progress']({ payload: { scan_total: 7 } });
    expect(pipeline.totalFilesCount).toBe(7);
    expect(pipeline.completedFilesCount).toBe(0);
  });

  it('handles directory cleanup deletion in finally block when aborted', async () => {
    config.input_directories = ['/mock/error-strict']; // This throws in mockIPC
    const { getByText } = render(Page);
    await new Promise((r) => setTimeout(r, 50));

    await fireEvent.click(getByText('Start Processing'));

    // Simulate process events that set totalFilesCount to 10. Since it throws, completedFilesCount stays 0.
    const processProgress = eventHandlers['process-progress'];
    if (processProgress) processProgress({ payload: { scan_total: 10 } });

    // Since it threw an error, completedFilesCount (0) < totalFilesCount (10), so it deletes the status
    await waitFor(() => expect(pipeline.directoryStatuses['/mock/error-strict']).toBeUndefined());
    await waitFor(() => expect(pipeline.processingActive).toBe(false));
  });

  it('handles abort error safely', async () => {
    config.crf = 98; // Trigger abort error
    const { getByText } = render(Page);
    pipeline.processingActive = true;
    await waitFor(() =>
      expect(getByText((content) => content.includes('Stop Execution'))).toBeInTheDocument()
    );
    await fireEvent.click(getByText((content) => content.includes('Stop Execution')));
    await waitFor(() => expect(pipeline.isAborting).toBe(false));
  });

  it('handles clear history error', async () => {
    config.crf = 99; // Trigger DB Error
    const { getByRole } = render(Page);
    await new Promise((r) => setTimeout(r, 50));

    const allCmds = filterCommands('');
    const clearCmd = allCmds.find((c) => c.id === 'clear-history');
    if (clearCmd && clearCmd.action) clearCmd.action();

    await waitFor(() =>
      expect(getByRole('button', { name: /Clear History/i })).toBeInTheDocument()
    );
    await fireEvent.click(getByRole('button', { name: /Clear History/i }));

    await waitFor(() =>
      expect(toastState.toasts.some((t) => t.message.includes('Failed to clear history'))).toBe(
        true
      )
    );
  });

  it('handles sync taskbar catch block', async () => {
    const consoleWarn = vi.spyOn(console, 'warn').mockImplementation(() => {});
    // 79: mock getCurrentWindow to throw sync error for taskbar effect
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    // @ts-expect-error mocking tauri
    getCurrentWindow.mockImplementationOnce(() => {
      throw new Error('Taskbar sync error');
    });

    if (!window.__TAURI_INTERNALS__) window.__TAURI_INTERNALS__ = {};
    window.__TAURI_INTERNALS__.metadata = {};

    pipeline.processingActive = true;
    pipeline.totalFilesCount = 10;
    pipeline.completedFilesCount = 5;

    render(Page);
    await new Promise((r) => setTimeout(r, 50));
    consoleWarn.mockRestore();
  });
});
