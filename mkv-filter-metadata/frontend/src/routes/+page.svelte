<script lang="ts">
  import CircleQuestionMark from '@lucide/svelte/icons/circle-question-mark';
  import CircleX from '@lucide/svelte/icons/circle-x';
  import Info from '@lucide/svelte/icons/info';
  import Monitor from '@lucide/svelte/icons/monitor';
  import Moon from '@lucide/svelte/icons/moon';
  import Sun from '@lucide/svelte/icons/sun';
  import Settings from '@lucide/svelte/icons/settings';
  import Terminal from '@lucide/svelte/icons/terminal';
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import type { ProgressBarStatus } from '@tauri-apps/api/window';
  import { onMount, tick } from 'svelte';

  import { config, appState, configState } from '../lib/stores/config.svelte';
  import { shortcuts } from '../lib/stores/shortcuts.svelte';
  import {
    pipeline,
    addLogs,
    emitLog,
    startPipelineTimer,
    stopPipelineTimer
  } from '../lib/stores/pipeline.svelte';
  import { addToast } from '../lib/stores/toast.svelte';
  import { registerCommand, unregisterCommand, paletteState } from '../lib/stores/commands.svelte';
  import type { DirectoryStats, EncoderCapabilities, PipelineSummary } from '#lib/types.ts';
  import {
    DirectoryStatsSchema,
    EncoderCapabilitiesSchema,
    PipelineSummarySchema
  } from '#lib/types.ts';
  import { z } from 'zod';
  import { formatDuration } from '../lib/utils/formatters';
  import { buildHistoryOptions } from '../lib/utils/historyOptions';
  import { formatError, isAbortError, type BackendError } from '../lib/utils/formatError';
  import { waitUntil } from '../lib/utils/waitUntil';
  import {
    TAURI_COMMANDS,
    TAURI_EVENTS,
    UI_STRINGS,
    LOG_MESSAGES,
    CLOSE_CLEANUP_TIMEOUT_MS
  } from '../lib/constants';

  import DirectoryQueue from '../lib/components/DirectoryQueue.svelte';
  import ConfigPanel from '../lib/components/ConfigPanel.svelte';
  import MetricsPanel from '../lib/components/MetricsPanel.svelte';
  import TerminalLog from '../lib/components/TerminalLog.svelte';
  import ConfirmationModal from '../lib/components/ConfirmationModal.svelte';
  import AboutModal from '../lib/components/AboutModal.svelte';

  const THEME_OPTIONS = [
    { value: 'light', label: 'Light theme', icon: Sun },
    { value: 'system', label: 'System theme', icon: Monitor },
    { value: 'dark', label: 'Dark theme', icon: Moon }
  ] as const;

  let queueComponent: ReturnType<typeof DirectoryQueue>;
  let terminalComponent: ReturnType<typeof TerminalLog>;
  let isDraggingOS = $state(false);
  let showClearHistoryModal = $state(false);
  let showAbortConfirmModal = $state(false);
  let showAboutModal = $state(false);
  let initialDirCheckDone = false;

  async function scrollToTerminalBottom(delay = 0, force = false) {
    await tick();
    if (delay > 0) {
      setTimeout(() => {
        if (terminalComponent) terminalComponent.scrollToBottom(force);
      }, delay);
    } else {
      if (terminalComponent) terminalComponent.scrollToBottom(force);
    }
  }

  // Taskbar Progress Synchronization
  let lastProgressPercentage = $state(-1);
  $effect(() => {
    try {
      if (!window.__TAURI_INTERNALS__?.metadata) return; // Prevent crashes in raw browser
      const appWindow = getCurrentWindow();
      if (pipeline.totalFilesCount > 0 && pipeline.processingActive) {
        if (pipeline.overallProgress !== lastProgressPercentage) {
          lastProgressPercentage = pipeline.overallProgress;
          if (pipeline.overallProgress < 100) {
            appWindow
              .setProgressBar({
                status: 'normal' as ProgressBarStatus,
                progress: pipeline.overallProgress
              })
              .catch(console.error);
          } else {
            appWindow.setProgressBar({ status: 'none' as ProgressBarStatus }).catch(console.error);
          }
        }
      } else if (!pipeline.processingActive && lastProgressPercentage !== -1) {
        lastProgressPercentage = -1;
        appWindow.setProgressBar({ status: 'none' as ProgressBarStatus }).catch(console.error);
      }
    } catch (err) {
      console.warn('Failed to sync taskbar progress:', err);
    }
  });

  $effect(() => {
    if (configState.isLoaded && !initialDirCheckDone && config.input_directories.length > 0) {
      initialDirCheckDone = true;
      (async () => {
        let removed = 0;
        const validDirs = [];
        for (const dir of config.input_directories) {
          try {
            const rawStats = await invoke<DirectoryStats>(TAURI_COMMANDS.GET_DIRECTORY_STATS, {
              dirPath: dir,
              fileExtensions: config.file_extensions,
              recursive: config.recursive,
              options: buildHistoryOptions(config)
            });
            const stats = DirectoryStatsSchema.parse(rawStats);
            if (stats.exists) {
              validDirs.push(dir);
            } else {
              removed++;
            }
          } catch {
            removed++;
          }
        }
        if (removed > 0) {
          config.input_directories = validDirs;
          addToast(`Removed ${removed} stale directory path(s) from queue.`, 'warning');
        }
      })();
    }
  });

  // ─── Register commands ───────────
  $effect(() => {
    registerCommand({
      id: 'start-pipeline',
      label: 'Start Processing Queue',
      shortcutHint: shortcuts.startPipeline,
      enabled: () => !pipeline.processingActive && config.input_directories.length > 0,
      action: () => executePipeline()
    });
    registerCommand({
      id: 'stop-pipeline',
      label: 'Stop Execution',
      shortcutHint: shortcuts.abortPipeline,
      enabled: () => pipeline.processingActive,
      action: () => abortPipeline()
    });
    registerCommand({
      id: 'clear-history',
      label: 'Clear Processing History',
      enabled: () => !pipeline.processingActive,
      action: () => clearHistory()
    });
    registerCommand({
      id: 'toggle-about',
      label: 'About MKV Filter Metadata',
      enabled: () => true,
      action: () => (showAboutModal = true)
    });

    return () => {
      unregisterCommand('start-pipeline');
      unregisterCommand('stop-pipeline');
      unregisterCommand('clear-history');
      unregisterCommand('toggle-about');
    };
  });

  onMount(() => {
    // Every listener is recorded the moment it is registered, so leaving the page while
    // start-up is still awaiting something cannot leak the ones already registered.
    const unlisteners: Array<() => void> = [];
    let disposed = false;
    const track = (unlisten: () => void): (() => void) => {
      if (disposed) unlisten();
      else unlisteners.push(unlisten);
      return unlisten;
    };
    const listenTracked: typeof listen = async (event, handler, options) =>
      track(await listen(event, handler, options));
    let scrollTimeout: ReturnType<typeof setTimeout> | null = null;

    const loadSidecarVersion = async (tool: SidecarTool) => {
      let version: string;
      try {
        const rawVer = await invoke<string>(TAURI_COMMANDS.GET_SIDECAR_VERSION, {
          binaryName: tool
        });
        version = z.string().parse(rawVer).trim();
      } catch {
        version = 'Error or Embedded';
      }
      if (tool === 'ffmpeg') appState.ffmpegVersion = version;
      if (tool === 'ffprobe') appState.ffprobeVersion = version;
      if (tool === 'mkvmerge') appState.mkvmergeVersion = version;
    };

    // Probing GPU encoders starts real encode sessions and can take seconds, so it runs
    // in the background; the encoder list simply fills in once it finishes.
    const loadEncoderCapabilities = async () => {
      try {
        const rawEncoders = await invoke<EncoderCapabilities>(
          TAURI_COMMANDS.GET_ENCODER_CAPABILITIES
        );
        appState.hardwareEncoders = EncoderCapabilitiesSchema.parse(rawEncoders);
      } catch (e) {
        emitLog(`[ERROR] Failed querying hardware encoder API integrations: ${e}`);
      }
    };

    const init = async () => {
      void loadEncoderCapabilities();
      await Promise.all(SIDECAR_TOOLS.map(loadSidecarVersion));

      await listenTracked(TAURI_EVENTS.DRAG_ENTER, () => {
        if (!pipeline.processingActive) isDraggingOS = true;
      });

      await listenTracked(TAURI_EVENTS.DRAG_LEAVE, () => {
        isDraggingOS = false;
      });

      await listenTracked<{ paths: string[] }>(TAURI_EVENTS.DRAG_DROP, (event) => {
        isDraggingOS = false;
        if (!pipeline.processingActive && event.payload?.paths && queueComponent) {
          queueComponent.handleDragDrop(event.payload.paths);
        }
      });

      await listenTracked<string[]>(TAURI_EVENTS.PROCESS_LOG, async (event) => {
        addLogs(...event.payload);
        if (!scrollTimeout) {
          scrollTimeout = setTimeout(async () => {
            scrollTimeout = null;
            await scrollToTerminalBottom();
          }, 100);
        }
      });

      await listenTracked<{
        progress?: number;
        intra_progress?: number;
        current_index?: number;
        total_files?: number;
        active_directory?: string;
        current_filename?: string;
        file_completed?: string;
        file_started?: string;
        file_path?: string;
        root_directory?: string;
        success?: boolean;
        scan_total?: number;
      }>(TAURI_EVENTS.PROCESS_PROGRESS, (event) => {
        if (event.payload.scan_total !== undefined) {
          pipeline.totalFilesCount = event.payload.scan_total;
          pipeline.completedFilesCount = 0;
          pipeline.clearActiveFiles();
        }
        if (event.payload.file_completed !== undefined) {
          pipeline.completedFilesCount++;
          delete pipeline.activeFiles[event.payload.file_completed];
          delete pipeline.activeFileRoots[event.payload.file_completed];

          if (event.payload.root_directory !== undefined) {
            const rootDir = event.payload.root_directory;
            pipeline.completedFilesPerDir[rootDir] =
              (pipeline.completedFilesPerDir[rootDir] || 0) + 1;

            if (event.payload.success === false) {
              pipeline.directoryErrors[rootDir] = true;
            }

            if (
              pipeline.directoryStats[rootDir] &&
              pipeline.completedFilesPerDir[rootDir] >= pipeline.directoryStats[rootDir].file_count
            ) {
              pipeline.directoryStatuses[rootDir] = 'done';
            }
          }
        }
        if (event.payload.file_started !== undefined) {
          const startedPath = event.payload.file_started;
          pipeline.activeFiles[startedPath] = 0;
          if (event.payload.root_directory !== undefined) {
            const startedRoot = event.payload.root_directory;
            pipeline.activeFileRoots[startedPath] = startedRoot;
            if (pipeline.directoryStatuses[startedRoot] === 'pending') {
              pipeline.directoryStatuses[startedRoot] = 'processing';
            }
          }
        }
        if (
          event.payload.intra_progress !== undefined &&
          event.payload.file_path !== undefined &&
          event.payload.file_path in pipeline.activeFiles
        ) {
          pipeline.activeFiles[event.payload.file_path] = event.payload.intra_progress;
        }
        if (event.payload.total_files !== undefined)
          pipeline.totalFilesCount = event.payload.total_files;

        if (event.payload.active_directory !== undefined) {
          pipeline.currentActiveDirectory = event.payload.active_directory;
        }
      });

      await listenTracked<number>(TAURI_EVENTS.LARGE_BATCH_WARNING, (event) => {
        addToast(
          `Large batch detected (${event.payload} files). Please ensure sufficient disk space.`,
          'warning'
        );
      });

      let historyFailureShown = false;
      await listenTracked<string>(TAURI_EVENTS.DB_INIT_FAILED, (event) => {
        historyFailureShown = true;
        addToast(`History Database failed to initialize: ${event.payload}`, 'error');
        emitLog(`[ERROR] History DB Error: ${event.payload}`);
      });

      // The backend opens the database before this page can listen, so it also keeps the
      // message for the page to fetch once.
      try {
        const historyNotice = await invoke<string | null>(TAURI_COMMANDS.TAKE_HISTORY_NOTICE);
        if (historyNotice && !historyFailureShown) {
          addToast(historyNotice, 'warning');
          emitLog(`[WARNING] ${historyNotice}`);
        }
      } catch (e) {
        console.warn('Could not read the history notice', e);
      }

      await listenTracked<{
        throttled: boolean;
        cpu_percent: number;
        available_memory_percent: number;
      }>(TAURI_EVENTS.RESOURCE_THROTTLE, (event) => {
        pipeline.resourceThrottled = event.payload.throttled;
        if (event.payload.throttled) {
          addToast(
            `Resource limits exceeded (CPU: ${event.payload.cpu_percent.toFixed(
              0
            )}%, Memory left: ${event.payload.available_memory_percent.toFixed(
              0
            )}%). Pausing new tasks...`,
            'warning'
          );
        } else {
          addToast('Resources recovered. Resuming pipeline...', 'success');
        }
      });

      const appWindow = getCurrentWindow();
      let isClosing = false;
      track(
        await appWindow.onCloseRequested((event) => {
          if (pipeline.processingActive) {
            event.preventDefault();
            if (isClosing) return;
            isClosing = true;
            (async () => {
              addToast(UI_STRINGS.ABORTING_EXECUTION, 'warning');
              emitLog(LOG_MESSAGES.WINDOW_CLOSE_MID_EXECUTION);
              await abortPipeline();
              // The run removes its temporary output after the children stop; wait for it
              // so closing the window does not leave partial files behind.
              await waitUntil(() => !pipeline.processingActive, CLOSE_CLEANUP_TIMEOUT_MS);
              await appWindow.destroy();
            })();
          }
        })
      );
    };

    init().catch((e) => console.error('Failed to initialize page:', e));

    return () => {
      disposed = true;
      for (const unlisten of unlisteners.splice(0)) unlisten();
    };
  });

  const SIDECAR_TOOLS = ['ffmpeg', 'ffprobe', 'mkvmerge'] as const;
  type SidecarTool = (typeof SIDECAR_TOOLS)[number];

  async function displaySidecarVersions() {
    emitLog(LOG_MESSAGES.QUERYING_SIDECAR);
    const tools = SIDECAR_TOOLS;
    for (const tool of tools) {
      try {
        const rawVer = await invoke<string>(TAURI_COMMANDS.GET_SIDECAR_VERSION, {
          binaryName: tool
        });
        const ver = z.string().parse(rawVer);
        emitLog(`${LOG_MESSAGES.SIDECAR_ASSET} ${tool.toUpperCase()}: ${ver.trim()}`);
      } catch {
        emitLog(
          `${LOG_MESSAGES.SIDECAR_ASSET} ${tool.toUpperCase()}: Verified embedded production binary instance asset active.`
        );
      }
    }
    emitLog(LOG_MESSAGES.DASH_SEPARATOR);
    await scrollToTerminalBottom(0, true);
  }

  async function executePipeline() {
    if (config.input_directories.length === 0) {
      addToast(UI_STRINGS.ADD_TARGET_DIR, 'warning');
      emitLog(LOG_MESSAGES.ERR_NO_TARGET_DIR);
      await scrollToTerminalBottom(0, true);
      return;
    }

    pipeline.processingActive = true;
    pipeline.clearActiveFiles();
    pipeline.completedFilesCount = 0;
    pipeline.completedFilesPerDir = {};
    pipeline.totalFilesCount = 0;
    pipeline.storageOriginalBytes = 0;
    pipeline.storageOutputBytes = 0;

    const startDate = new Date();
    pipeline.consoleLogs = []; // Clear for new run
    try {
      await invoke<void>(TAURI_COMMANDS.INITIALIZE_SESSION_LOG);
    } catch (err) {
      // Without this the interface would stay in the processing state forever.
      pipeline.processingActive = false;
      addToast(`${UI_STRINGS.SESSION_LOG_INIT_FAILED} ${String(err)}`, 'error');
      return;
    }
    emitLog(
      UI_STRINGS.PIPELINE_INITIALIZATION_AUTH,
      `${UI_STRINGS.SESSION_STARTED_AT} ${startDate.toLocaleString()}`
    );

    const initialStatuses: Record<string, 'pending'> = {};
    for (const dir of config.input_directories) {
      initialStatuses[dir] = 'pending';
    }
    pipeline.directoryStatuses = initialStatuses as Record<
      string,
      'pending' | 'processing' | 'done' | 'error'
    >;
    pipeline.directoryErrors = {};
    pipeline.currentActiveDirectory = null;

    startPipelineTimer();
    await displaySidecarVersions();
    let finishedSummary: PipelineSummary | null = null;
    try {
      const tempDirectoryStats: Record<string, DirectoryStats> = {};
      for (const dir of config.input_directories) {
        try {
          const rawStats = await invoke<DirectoryStats>(TAURI_COMMANDS.GET_DIRECTORY_STATS, {
            dirPath: dir,
            fileExtensions: config.file_extensions,
            recursive: config.recursive,
            options: buildHistoryOptions(config)
          });
          const stats = DirectoryStatsSchema.parse(rawStats);
          tempDirectoryStats[dir] = stats;
        } catch {
          tempDirectoryStats[dir] = {
            exists: false,
            file_count: 0,
            total_size_bytes: 0,
            files: [],
            history_skipped_count: 0,
            history_skipped_bytes: 0
          };
        }
      }
      pipeline.directoryStats = tempDirectoryStats;

      for (const dir of config.input_directories) {
        if (tempDirectoryStats[dir].file_count === 0) {
          pipeline.directoryStatuses[dir] = 'skipped';
        }
      }

      pipeline.hasProcessClicked = true;

      let payload = {
        ...config,
        crf: String(config.crf)
      };

      const rawSummary = await invoke<PipelineSummary>(TAURI_COMMANDS.PROCESS_VIDEO_PIPELINE, {
        payload
      });
      const summary = PipelineSummarySchema.parse(rawSummary);
      finishedSummary = summary;

      pipeline.storageOriginalBytes = summary.original_size_bytes;
      pipeline.storageOutputBytes = summary.output_size_bytes;

      pipeline.completedFilesCount = pipeline.totalFilesCount;
      pipeline.clearActiveFiles();

      try {
        if (config.notifications) {
          const { isPermissionGranted, requestPermission, sendNotification } =
            await import('@tauri-apps/plugin-notification');
          let permissionGranted = await isPermissionGranted();
          if (!permissionGranted) {
            const permission = await requestPermission();
            permissionGranted = permission === 'granted';
          }
          if (permissionGranted) {
            sendNotification({
              title: 'MKV Filter Metadata',
              body: UI_STRINGS.PIPELINE_COMPLETED
            });
          }
        }
      } catch (e) {
        console.warn('Failed to send desktop notification', e);
      }
    } catch (err) {
      // A user abort is reported by the abort handler; it is not a failure.
      if (!isAbortError(err as BackendError)) {
        const errMsg = formatError(err as BackendError);
        addToast(`${UI_STRINGS.PIPELINE_EXECUTION_FAILED} ${errMsg}`, 'error');
        emitLog(`${LOG_MESSAGES.PIPELINE_FAILURE} ${errMsg}`);
      }
    } finally {
      if (pipeline.isAborting) {
        addToast(UI_STRINGS.RESOURCES_RELEASED, 'success');
        pipeline.isAborting = false;
      }
      pipeline.processingActive = false;
      pipeline.statsRefreshCount++;
      stopPipelineTimer();

      pipeline.clearActiveFiles();

      for (const key in pipeline.directoryStatuses) {
        if (
          pipeline.directoryStatuses[key] === 'processing' ||
          pipeline.directoryStatuses[key] === 'pending'
        ) {
          if (
            pipeline.completedFilesCount >= pipeline.totalFilesCount &&
            pipeline.totalFilesCount > 0
          ) {
            pipeline.directoryStatuses[key] = 'done';
          } else {
            delete pipeline.directoryStatuses[key];
          }
        }
      }

      const endDate = new Date();
      const elapsedMs = endDate.getTime() - pipeline.startTime;
      const finalTimeStr = formatDuration(elapsedMs);
      pipeline.runningTimeFormatted = finalTimeStr;

      // Populate lastRunSummary for MetricsPanel idle display
      const savedPercent =
        pipeline.storageOriginalBytes > 0
          ? ((pipeline.storageOriginalBytes - pipeline.storageOutputBytes) /
              pipeline.storageOriginalBytes) *
            100
          : 0;
      pipeline.lastRunSummary = {
        filesProcessed: finishedSummary?.successful_files ?? 0,
        timeFormatted: finalTimeStr,
        storageSavedPercent: savedPercent,
        originalBytes: pipeline.storageOriginalBytes,
        outputBytes: pipeline.storageOutputBytes
      };

      if (finishedSummary !== null) {
        const {
          failed_files: failedFiles,
          successful_files: succeededFiles,
          skipped_files: skippedFiles
        } = finishedSummary;
        if (failedFiles === 0) {
          addToast(`${UI_STRINGS.PIPELINE_EXECUTION_COMPLETE} (${finalTimeStr})`, 'success');
        } else if (succeededFiles === 0 && skippedFiles === 0) {
          addToast(`${UI_STRINGS.PIPELINE_ALL_FAILED} (${finalTimeStr})`, 'error');
        } else {
          addToast(
            `${UI_STRINGS.PIPELINE_COMPLETED_WITH_FAILURES} ${failedFiles} (${finalTimeStr})`,
            'warning'
          );
        }
      }
      emitLog(
        `${UI_STRINGS.SESSION_FINISHED_AT} ${endDate.toLocaleString()}`,
        `${UI_STRINGS.TOTAL_CONVERSION_TIME} ${finalTimeStr}`
      );

      await scrollToTerminalBottom(0, true);
    }
  }

  async function abortPipeline() {
    if (pipeline.isAborting) return;
    pipeline.isAborting = true;
    try {
      addToast(UI_STRINGS.HALT_INSTRUCTION_ISSUED, 'warning');
      emitLog(LOG_MESSAGES.HALT_TERMINATING);
      await scrollToTerminalBottom(0, true);

      await invoke<void>(TAURI_COMMANDS.ABORT_VIDEO_PIPELINE);
      emitLog(LOG_MESSAGES.PROCESSING_STOPPED);
    } catch (err) {
      emitLog(`${LOG_MESSAGES.ERR_TERMINATING_WORKERS} ${err}`);
      pipeline.isAborting = false;
    } finally {
      await scrollToTerminalBottom(40, true);
    }
  }

  function clearHistory() {
    showClearHistoryModal = true;
  }

  async function executeClearHistory() {
    showClearHistoryModal = false;
    try {
      await invoke<void>(TAURI_COMMANDS.CLEAR_PROCESSING_HISTORY);
      pipeline.historyClearTimestamp = Date.now();
      addToast(UI_STRINGS.CLEAR_HISTORY_SUCCESS, 'success');
    } catch (e) {
      const errMsg = formatError(e as BackendError);
      addToast(`${UI_STRINGS.CLEAR_HISTORY_FAILED} ${errMsg}`, 'error');
    }
  }

  function handleWindowKeydown(e: KeyboardEvent) {
    // If palette is open, all other keys are handled by CommandPalette itself
    if (paletteState.isOpen) return;

    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return;

    // Keys pressed inside a dialog (for example Escape to cancel it) belong to that dialog.
    if (e.target instanceof Element && e.target.closest('[role="dialog"]')) return;
    if (showAbortConfirmModal || showClearHistoryModal) return;

    const keyCombo = [];
    if (e.ctrlKey) keyCombo.push('Ctrl');
    if (e.shiftKey) keyCombo.push('Shift');
    if (e.altKey) keyCombo.push('Alt');

    let key = e.key;
    if (key === ' ') key = 'Space';
    if (key.length === 1) key = key.toUpperCase();
    if (!['Control', 'Shift', 'Alt', 'Meta'].includes(e.key)) {
      keyCombo.push(key);
    }

    const comboStr = keyCombo.join('+');

    if (comboStr === shortcuts.startPipeline && !pipeline.processingActive) {
      if (config.input_directories.length > 0) {
        e.preventDefault();
        executePipeline();
      }
    } else if (comboStr === shortcuts.abortPipeline && pipeline.processingActive) {
      // A stray key press must not end a long job, so ask first.
      e.preventDefault();
      showAbortConfirmModal = true;
    }
  }

  function handlePointerMove(e: PointerEvent) {
    if (queueComponent) queueComponent.handleGlobalPointerMove(e);
  }

  function handlePointerUp() {
    if (queueComponent) queueComponent.handleGlobalPointerUp();
  }
</script>

<svelte:window
  onkeydown={handleWindowKeydown}
  onpointermove={handlePointerMove}
  onpointerup={handlePointerUp}
  onpointercancel={handlePointerUp}
/>

<main class="app-container">
  <header class="navbar-layer">
    <h1>MKV Filter Metadata</h1>
    <div class="nav-actions">
      <div class="theme-selector" role="radiogroup" aria-label="Color theme">
        {#each THEME_OPTIONS as option (option.value)}
          <button
            type="button"
            role="radio"
            class={['theme-option', { active: config.theme === option.value }]}
            aria-checked={config.theme === option.value}
            aria-label={option.label}
            title={option.label}
            onclick={() => (config.theme = option.value)}
          >
            <option.icon size={14} />
          </button>
        {/each}
      </div>
      <button
        class="theme-toggle-icon-btn"
        aria-label="Open command palette"
        title="Command palette (Ctrl+K)"
        onclick={() => (paletteState.isOpen = true)}
      >
        <Terminal size={16} />
      </button>
      <a
        class="theme-toggle-icon-btn no-underline d-flex"
        href="/guide"
        aria-label="How To Use Guide"
        title="How To Use Guide"
      >
        <CircleQuestionMark size={18} />
      </a>
      <a
        class="theme-toggle-icon-btn no-underline"
        href="/settings"
        aria-label="Settings"
        title="Settings"
      >
        <Settings size={18} />
      </a>
      <button
        class="theme-toggle-icon-btn"
        onclick={() => (showAboutModal = true)}
        aria-label="About Application"
        title="About Application"
      >
        <Info size={18} />
      </button>
    </div>
  </header>

  <!-- Three-tier responsive layout.
       Tier 1 (<800px):   single column — form-workspace-pane scrolls, output below.
       Tier 2 (≥800px):   two columns — form | divider | output, each independently scrollable.
       Tier 3 (≥1400px):  three columns — queue | config | output.
       Layout primitives live in app.scss so all routes share the same shell.
  -->
  <div class="content-scroll-area">
    <div class="left-column-wrapper">
      <div class="form-workspace-pane">
        <div class="form-workspace-card">
          <DirectoryQueue bind:this={queueComponent} {isDraggingOS} />

          <div class="action-row">
            {#if pipeline.processingActive}
              <button
                class="action-abort-btn"
                onclick={abortPipeline}
                disabled={pipeline.isAborting}
              >
                {#if pipeline.isAborting}
                  <span>Aborting...</span>
                {:else}
                  <CircleX size={16} />
                  <span>Stop Execution ({shortcuts.abortPipeline})</span>
                {/if}
              </button>
            {:else}
              <button
                class="action-trigger-btn"
                onclick={executePipeline}
                disabled={config.input_directories.length === 0}
              >
                Start Processing
              </button>
            {/if}
          </div>
        </div>
      </div>

      <div class="config-workspace-pane">
        <div class="form-workspace-card">
          <ConfigPanel onclearhistory={clearHistory} />
        </div>
      </div>
    </div>

    <div class="output-workspace-pane">
      <!-- MetricsPanel is always mounted — no conditional guard.
           Eliminates the layout jump on every pipeline start. -->
      <MetricsPanel />
      <TerminalLog bind:this={terminalComponent} />
    </div>
  </div>

  <ConfirmationModal
    show={showClearHistoryModal}
    title="Clear History"
    message={UI_STRINGS.CLEAR_HISTORY_CONFIRMATION}
    confirmText="Clear History"
    cancelText="Cancel"
    onConfirm={executeClearHistory}
    onCancel={() => (showClearHistoryModal = false)}
  />

  <ConfirmationModal
    show={showAbortConfirmModal}
    title="Stop Processing"
    message={UI_STRINGS.ABORT_CONFIRMATION}
    confirmText="Stop"
    cancelText="Keep Running"
    onConfirm={() => {
      showAbortConfirmModal = false;
      abortPipeline();
    }}
    onCancel={() => (showAbortConfirmModal = false)}
  />

  <AboutModal show={showAboutModal} onClose={() => (showAboutModal = false)} />
</main>

<style lang="scss">
  /* .app-container, .content-scroll-area, .form-workspace-pane, .output-workspace-pane
     are defined in app.scss and shared across all routes. */

  .navbar-layer {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 0.1rem 0 0.25rem 0;
    margin-top: 0;
    flex-shrink: 0;
    z-index: 10;

    h1 {
      font-size: 1.25rem;
      font-weight: 700;
      margin: 0;
      color: var(--text-primary);
    }
  }

  .nav-actions {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }

  .theme-selector {
    display: flex;
    gap: 2px;
    padding: 2px;
    margin-right: 0.25rem;
    background: var(--bg-surface);
    border: 1px solid var(--border-color);
    border-radius: 999px;
  }

  .theme-option {
    width: 26px;
    height: 26px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    border: none;
    border-radius: 50%;
    background: transparent;
    color: var(--text-secondary);
    cursor: pointer;
    transition:
      background-color 0.2s ease,
      color 0.2s ease;

    &:hover {
      color: var(--text-primary);
    }

    &.active {
      background: var(--accent-color);
      color: #ffffff;
    }
  }

  .theme-toggle-icon-btn {
    background: var(--bg-surface);
    border: 1px solid var(--border-color);
    color: var(--text-primary);
    border-radius: 50%;
    cursor: pointer;
    font-size: 1rem;
    width: 30px;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    transition:
      background-color 0.2s ease,
      border-color 0.2s ease,
      color 0.2s ease,
      opacity 0.2s ease;

    &:hover {
      background: var(--border-color);
    }
  }

  .action-row {
    margin-top: auto;
    display: flex;
    width: 100%;
    align-items: center;
    gap: 0.75rem;
    flex-shrink: 0;
  }

  .action-trigger-btn {
    flex: 1;
    display: flex;
    justify-content: center;
    align-items: center;
    gap: 0.4rem;
    background-color: var(--accent-color);
    color: white;
    border: none;
    padding: 0.5rem 1.5rem;
    border-radius: 12px;
    padding-block: 0.65rem;
    font-size: 0.85rem;
    font-weight: 700;
    cursor: pointer;
    transition: background-color 0.15s;

    &:hover:not(:disabled) {
      background-color: var(--accent-hover);
    }
    &:disabled {
      opacity: 0.4;
      cursor: not-allowed;
    }
  }

  .action-abort-btn {
    flex: 1;
    display: flex;
    justify-content: center;
    align-items: center;
    gap: 0.4rem;
    background-color: var(--danger-color);
    color: white;
    border: none;
    padding: 0.5rem 1.25rem;
    border-radius: 12px;
    padding-block: 0.65rem;
    font-size: 0.85rem;
    font-weight: 700;
    cursor: pointer;
    transition: background-color 0.15s;

    &:hover {
      background-color: var(--danger-hover);
    }
  }

  /* Static spacing and text rules that used to be inline styles (the CSP blocks inline styles). */
  .no-underline {
    text-decoration: none;
  }

  .d-flex {
    display: flex;
  }
</style>
