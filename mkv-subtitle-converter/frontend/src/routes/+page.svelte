<script lang="ts">
  import CircleQuestionMark from '@lucide/svelte/icons/circle-question-mark';
  import Info from '@lucide/svelte/icons/info';
  import Play from '@lucide/svelte/icons/play';
  import Settings from '@lucide/svelte/icons/settings';
  import Square from '@lucide/svelte/icons/square';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { onMount } from 'svelte';
  import { invoke, Channel } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow, type ProgressBarStatus } from '@tauri-apps/api/window';
  import { open } from '@tauri-apps/plugin-dialog';
  import { sendNotification } from '@tauri-apps/plugin-notification';

  import DirectoryQueue from '#lib/components/DirectoryQueue.svelte';
  import ConversionPanel from '#lib/components/ConversionPanel.svelte';
  import MetricsPanel from '#lib/components/MetricsPanel.svelte';
  import TerminalLog from '#lib/components/TerminalLog.svelte';
  import AboutModal from '#lib/components/AboutModal.svelte';
  import ConfirmationModal from '#lib/components/ConfirmationModal.svelte';
  import ThemeToggle from '#lib/components/ThemeToggle.svelte';
  import { config, configState } from '#lib/stores/config.svelte.ts';
  import { toast, removeToast } from '#lib/stores/toast.svelte.ts';
  import {
    pipeline,
    resetPipeline,
    startPipelineTimer,
    stopPipelineTimer,
    handleStartedScanned,
    handleFileProcessed,
    handleFinished,
    handleCancelled,
    handleFolderStatusUpdate
  } from '#lib/stores/pipeline.svelte.ts';
  import { registerShortcut } from '#lib/stores/shortcuts.svelte.ts';

  import {
    RunSummarySchema,
    type DirectoryStats,
    type IpcPayloadData,
    type RunSummary
  } from '#lib/types/ipc.ts';
  import {
    CMD_PROCESS_MKV_DIRECTORY,
    CMD_ABORT_PROCESSING,
    CMD_GET_DIRECTORY_STATS,
    CMD_CLEAR_PROCESSING_HISTORY,
    EVENT_LARGE_BATCH_WARNING,
    UI_STRINGS
  } from '#lib/constants.ts';

  // UI state
  let showAbout = $state(false);
  let showClearHistoryConfirm = $state(false);
  let showStopConfirm = $state(false);
  // The large-batch warning stays until the run ends, then it is removed.
  let batchToastId: string | null = null;

  function dismissBatchToast() {
    if (batchToastId) removeToast(batchToastId);
    batchToastId = null;
  }
  let isDragging = $state(false);
  let queueCounts = $state({ mkv: 0, srt: 0 });

  // Derived from config
  const selectedFolders = $derived(config.input_directories);

  // True when this run will permanently delete source .srt files.
  const willDeleteSources = $derived(
    config.conversion_mode !== 'embedded' && config.delete_source_srt
  );
  const startTitle = $derived.by(() => {
    let t = 'Start Conversion (Ctrl+Enter)';
    if (pipeline.filesFailed > 0) {
      t += '\nPreviously successful files will be automatically skipped.';
    }
    if (willDeleteSources) t += `\n${UI_STRINGS.deleteSource.startWarning}`;
    return t;
  });

  // Derived from pipeline
  const isProcessing = $derived(pipeline.status === 'processing' || pipeline.status === 'scanning');
  const pipelineProgress = $derived(
    pipeline.totalFiles > 0
      ? Math.min(100, (pipeline.filesProcessed / pipeline.totalFiles) * 100)
      : 0
  );

  // -------------------------------------------------------------------------
  // Folder Management
  // -------------------------------------------------------------------------

  async function addFolder() {
    if (isProcessing) return;
    try {
      const selected = await open({ directory: true, multiple: true });
      if (!selected) return;
      const paths = Array.isArray(selected) ? selected : [selected];
      let added = false;
      for (const p of paths) {
        if (!config.input_directories.includes(p)) {
          config.input_directories = [...config.input_directories, p];
          added = true;
        }
      }
      if (added && pipeline.status === 'done') {
        pipeline.status = 'idle';
      }
    } catch (e) {
      toast.error(`Failed to open folder dialog: ${e}`);
    }
  }

  function removeFolder(folder: string) {
    config.input_directories = config.input_directories.filter((f) => f !== folder);
    if (config.input_directories.length === 0) {
      resetPipeline();
    }
  }

  function clearAllFolders() {
    config.input_directories = [];
    resetPipeline();
  }

  function reorderFolders(newFolders: string[]) {
    config.input_directories = newFolders;
  }

  // Only folders can be queued: a file would make the backend refuse the whole run.
  async function addDroppedPaths(dropped: string[]) {
    const rejected: string[] = [];
    let added = false;
    for (const p of dropped) {
      if (config.input_directories.includes(p)) continue;
      let isFolder: boolean;
      try {
        const stats = await invoke<DirectoryStats>(CMD_GET_DIRECTORY_STATS, {
          dirPath: p,
          recursive: false,
          mode: 'both'
        });
        isFolder = stats.exists;
      } catch {
        isFolder = false;
      }
      if (isFolder) {
        config.input_directories = [...config.input_directories, p];
        added = true;
      } else {
        rejected.push(p);
      }
    }
    if (rejected.length > 0) {
      toast.warning(`Only folders can be added. Skipped: ${rejected.join(', ')}`);
    }
    if (added && pipeline.status === 'done') {
      pipeline.status = 'idle';
    }
  }

  // -------------------------------------------------------------------------
  // Drag & Drop
  // -------------------------------------------------------------------------

  onMount(() => {
    let unlistenDragEnter: (() => void) | undefined;
    let unlistenBatch: (() => void) | undefined;
    let destroyed = false; // a listener that resolves after teardown is removed at once

    (async () => {
      try {
        const { getCurrentWebview } = await import('@tauri-apps/api/webview');
        const webview = getCurrentWebview();

        const dragUnlisten = await webview.onDragDropEvent((event) => {
          if (event.payload.type === 'enter' || event.payload.type === 'over') {
            if (!isProcessing) isDragging = true;
          } else if (event.payload.type === 'leave') {
            isDragging = false;
          } else if (event.payload.type === 'drop') {
            isDragging = false;
            if (event.payload.paths && !isProcessing) void addDroppedPaths(event.payload.paths);
          }
        });

        if (destroyed) dragUnlisten();
        else unlistenDragEnter = dragUnlisten;

        // Large-batch warning event.
        const batchUnlisten = await listen<number>(EVENT_LARGE_BATCH_WARNING, (e) => {
          dismissBatchToast();
          batchToastId = toast.warning(
            `Large batch detected: ${e.payload} files. This may take a while.`,
            0 // stays until the run ends
          );
        });
        if (destroyed) batchUnlisten();
        else unlistenBatch = batchUnlisten;
      } catch {
        /* not in Tauri context */
      }
    })();

    return () => {
      destroyed = true;
      if (unlistenDragEnter) unlistenDragEnter();
      if (unlistenBatch) unlistenBatch();
    };
  });

  $effect(() => {
    try {
      const appWindow = getCurrentWindow();
      if (isProcessing) {
        appWindow.setProgressBar({
          status: 'normal' as ProgressBarStatus,
          progress: Math.floor(pipelineProgress)
        });
      } else {
        appWindow.setProgressBar({
          status: 'none' as ProgressBarStatus
        });
      }
    } catch {
      // Ignore errors when running outside Tauri
    }
  });

  $effect(() => {
    if (!configState.isLoaded) return;

    const deregister = [
      registerShortcut({
        id: 'addFolder',
        pattern: config.shortcuts.addFolder || 'Ctrl+o',
        action: addFolder
      }),
      registerShortcut({
        id: 'startConversion',
        pattern: config.shortcuts.startConversion || 'Ctrl+Enter',
        action: startProcessing
      }),
      registerShortcut({
        id: 'stopConversion',
        pattern: config.shortcuts.stopConversion || 'Escape',
        // The Stop button stops at once. The key asks first, so a stray key press cannot end a run.
        action: () => {
          if (isProcessing) showStopConfirm = true;
        }
      }),
      registerShortcut({
        id: 'resetQueue',
        pattern: config.shortcuts.resetQueue || 'Ctrl+r',
        action: () => {
          if (!isProcessing) {
            config.input_directories = [];
            resetPipeline();
          }
        }
      }),
      registerShortcut({
        id: 'openAbout',
        pattern: config.shortcuts.openAbout || 'F1',
        action: () => {
          showAbout = !showAbout;
        }
      })
    ];

    return () => {
      deregister.forEach((d) => d());
    };
  });

  // -------------------------------------------------------------------------
  // Processing
  // -------------------------------------------------------------------------

  async function startProcessing() {
    if (isProcessing) return;
    if (selectedFolders.length === 0) {
      toast.warning('Please add at least one folder to the queue.');
      return;
    }

    dismissBatchToast();
    resetPipeline();
    pipeline.status = 'scanning';

    startPipelineTimer();

    const channel = new Channel<IpcPayloadData>();

    channel.onmessage = (payload) => {
      if (payload.type === 'startedScanned') {
        handleStartedScanned(
          payload.payload.totalCount,
          payload.payload.folderCounts,
          payload.payload.mkvCount,
          payload.payload.srtCount
        );
      } else if (payload.type === 'fileProcessed') {
        handleFileProcessed(
          payload.payload.processed,
          payload.payload.converted,
          payload.payload.rootDirectory
        );
      } else if (payload.type === 'folderStatusUpdate') {
        handleFolderStatusUpdate(payload.payload.folder, payload.payload.status);
      } else if (payload.type === 'cancelled') {
        handleCancelled();
        toast.info('Processing was cancelled.');
      }
    };

    try {
      const rawSummary = await invoke(CMD_PROCESS_MKV_DIRECTORY, {
        paths: selectedFolders,
        recursive: config.recursive,
        concurrency: config.concurrency,
        mode: config.conversion_mode,
        collision: config.collision_policy,
        deleteSourceSrt: config.delete_source_srt,
        onProgress: channel
      });

      if (rawSummary) {
        const parsed = RunSummarySchema.safeParse(rawSummary);
        if (parsed.success) {
          handleFinished(parsed.data);
          if (!parsed.data.cancelled) onFinished();
        } else {
          toast.error('Finished payload failed validation! ' + String(parsed.error));
          handleFinished(rawSummary as Partial<RunSummary>);
          onFinished();
        }
      } else {
        toast.error('Raw summary was empty/undefined!');
      }
    } catch (e) {
      toast.error(`Processing failed: ${e}`);
      pipeline.status = 'idle';
      stopPipelineTimer();
    } finally {
      dismissBatchToast();
    }
  }

  // The prompt closes by itself when the run ends while it is open.
  $effect(() => {
    if (!isProcessing) showStopConfirm = false;
  });

  async function stopProcessing() {
    if (!isProcessing) return;
    try {
      await invoke(CMD_ABORT_PROCESSING);
    } catch (e) {
      toast.error(`Failed to abort: ${e}`);
    }
  }

  async function onFinished() {
    const msg =
      pipeline.tracksConverted > 0
        ? `Done! Converted ${pipeline.tracksConverted} subtitle(s).`
        : `Done. No subtitles were converted.`;

    toast.success(msg);

    if (config.notifications) {
      try {
        await sendNotification({
          title: 'MKV Subtitle Converter',
          body: msg
        });
      } catch {
        /* notification permission not granted */
      }
    }
  }

  async function clearHistory() {
    try {
      await invoke(CMD_CLEAR_PROCESSING_HISTORY);
      toast.success('Processing history cleared. All files will be re-processed on the next run.');
    } catch (e) {
      toast.error(`Failed to clear history: ${e}`);
    } finally {
      showClearHistoryConfirm = false;
    }
  }
</script>

<svelte:head>
  <title>MKV Subtitle Extractor Converter</title>
  <meta
    name="description"
    content="Batch-convert embedded MKV subtitle tracks and loose SRT files to ASS format"
  />
</svelte:head>

<main class="page">
  <!-- ===== HEADER ===== -->
  <header class="app-header">
    <div class="header-brand">
      <img class="header-icon" src="/app-icon.svg" alt="" width="35" height="35" />
      <div>
        <h1 class="header-title">MKV Subtitle Extractor Converter</h1>
        <p class="header-subtitle">Batch-convert embedded and loose subtitles to ASS format</p>
      </div>
    </div>

    <div class="header-actions">
      <ThemeToggle />

      <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
      <a href="/guide" class="icon-btn" title="How To Use" aria-label="Open Guide">
        <CircleQuestionMark />
      </a>

      <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
      <a href="/settings" class="icon-btn" title="Settings" aria-label="Settings">
        <Settings />
      </a>

      <button
        class="icon-btn"
        onclick={() => (showClearHistoryConfirm = true)}
        disabled={isProcessing}
        title="Clear Processing History"
        aria-label="Clear processing history"
      >
        <Trash2 />
      </button>

      <button
        class="icon-btn"
        onclick={() => (showAbout = true)}
        title="About (F1)"
        aria-label="Open About"
      >
        <Info />
      </button>
    </div>
  </header>

  <div class="scrollable-content">
    <div class="workspace">
      <!-- ===== OPTIONS + ACTION (left rail) ===== -->
      <aside class="rail" aria-label="Conversion options">
        <ConversionPanel
          bind:mode={config.conversion_mode}
          bind:collision={config.collision_policy}
          bind:deleteSource={config.delete_source_srt}
          bind:recursive={config.recursive}
          disabled={isProcessing}
          mkvCount={queueCounts.mkv}
          srtCount={queueCounts.srt}
        />

        <!-- ===== ACTION BAR ===== -->
        <div class="action-bar">
          {#if isProcessing}
            <button
              class="btn btn-danger"
              onclick={(e) => {
                stopProcessing();
                e.currentTarget.blur();
              }}
              id="btn-stop"
            >
              <Square fill="currentColor" />
              Stop (Esc)
            </button>
          {:else}
            <button
              class="btn btn-primary"
              onclick={(e) => {
                startProcessing();
                e.currentTarget.blur();
              }}
              disabled={selectedFolders.length === 0}
              id="btn-start"
              title={startTitle}
            >
              <Play fill="currentColor" />
              {pipeline.status === 'idle' ||
              pipeline.status === 'done' ||
              pipeline.status === 'cancelled'
                ? 'Start Conversion'
                : 'Processing…'}
            </button>
          {/if}
          {#if willDeleteSources && !isProcessing}
            <p class="delete-note" role="note">
              Source .srt files will be permanently deleted after a verified conversion.
            </p>
          {/if}
        </div>
      </aside>

      <!-- ===== FOLDER QUEUE + METRICS (main column) ===== -->
      <div class="main-col">
        <section class="section">
          <DirectoryQueue
            folders={selectedFolders}
            disabled={isProcessing}
            directoryStatuses={pipeline.directoryStatuses}
            folderCounts={pipeline.folderCounts}
            completedFilesPerDir={pipeline.completedFilesPerDir}
            {isDragging}
            onAdd={addFolder}
            onRemove={removeFolder}
            onClearAll={clearAllFolders}
            onReorder={reorderFolders}
            onStats={(totals) => (queueCounts = totals)}
          />
        </section>

        <!-- ===== METRICS ===== -->
        <section class="section">
          <MetricsPanel
            totalFiles={pipeline.totalFiles}
            filesProcessed={pipeline.filesProcessed}
            filesSucceeded={pipeline.filesSucceeded}
            filesFailed={pipeline.filesFailed}
            filesSkipped={pipeline.filesSkipped}
            filesNoTracks={pipeline.filesNoTracks}
            filesSkippedExisting={pipeline.filesSkippedExisting}
            sourcesDeleted={pipeline.sourcesDeleted}
            mkvFound={pipeline.mkvFound}
            srtFound={pipeline.srtFound}
            tracksConverted={pipeline.tracksConverted}
            progress={pipelineProgress}
            elapsedSeconds={pipeline.elapsedSeconds}
            elapsedMs={pipeline.elapsedMs}
            status={pipeline.status}
          />
        </section>
      </div>

      <!-- ===== TERMINAL LOG ===== -->
      <section class="section log-col">
        <TerminalLog
          logs={pipeline.logs}
          logsDropped={pipeline.logsDropped}
          maxHeight="var(--log-height)"
        />
      </section>
    </div>
  </div>
</main>

<!-- ===== MODALS ===== -->
{#if showAbout}
  <AboutModal onClose={() => (showAbout = false)} />
{/if}

{#if showStopConfirm}
  <ConfirmationModal
    title="Stop Conversion"
    message="Stop the current run? Files that are already converted stay in place."
    confirmLabel="Stop"
    cancelLabel="Keep Running"
    dangerous={true}
    onConfirm={async () => {
      showStopConfirm = false;
      await stopProcessing();
    }}
    onCancel={() => (showStopConfirm = false)}
  />
{/if}

{#if showClearHistoryConfirm}
  <ConfirmationModal
    title="Clear Processing History"
    message="This will delete all records of previously processed files. All files in your queue will be re-processed on the next run. This cannot be undone."
    confirmLabel="Clear History"
    dangerous={true}
    onConfirm={clearHistory}
    onCancel={() => (showClearHistoryConfirm = false)}
  />
{/if}

<style lang="scss">
  .page {
    width: 100%;
    max-width: 1680px;
    margin: 0 auto;
    padding: 24px 20px 0;
    display: flex;
    flex-direction: column;
    gap: 0;
    height: 100vh;
    overflow: hidden;
  }

  // ── Header ──────────────────────────────────────────────────────────
  .app-header {
    flex-shrink: 0;
    display: flex;
    flex-wrap: wrap; // buttons drop under the title instead of leaving the window at large zoom
    gap: 8px 12px;
    align-items: flex-start;
    justify-content: space-between;
    padding-top: 8px;
    padding-right: 52px; // leave room for theme toggle button
    margin-bottom: 16px;
  }

  .scrollable-content {
    flex: 1;
    overflow-y: auto;
    padding-bottom: 32px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding-right: 8px; /* space for scrollbar */
    scrollbar-width: thin;
    scrollbar-color: var(--border-color) transparent;
  }

  .header-brand {
    display: flex;
    align-items: center;
    gap: 14px;
    flex: 1 1 260px;
    min-width: 0;
  }

  .header-icon {
    display: block;
    width: 35px;
    height: 35px;
    flex-shrink: 0;
  }

  .header-title {
    font-size: 1.35rem;
    font-weight: 700;
    margin: 0;
    background: linear-gradient(135deg, var(--text-primary) 0%, var(--accent-color) 100%);
    -webkit-background-clip: text;
    -webkit-text-fill-color: transparent;
    background-clip: text;
    line-height: 1.2;
  }

  .header-subtitle {
    font-size: 0.78rem;
    color: var(--text-secondary);
    margin: 4px 0 0;
  }

  .header-actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }

  // ── Sections ─────────────────────────────────────────────────────────

  // ── Workspace shell ───────────────────────────────────────────────────
  // One column below 800px, two from 800px (options rail | queue, metrics, log),
  // three from 1400px (options rail | queue and metrics | log).
  .workspace {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    grid-template-areas:
      'rail'
      'main'
      'log';
    gap: 16px;
    align-items: start;
  }

  .rail {
    grid-area: rail;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }

  .main-col {
    grid-area: main;
    display: flex;
    flex-direction: column;
    gap: 16px;
    min-width: 0;
  }

  .log-col {
    grid-area: log;
    --log-height: 300px;
    min-width: 0;
  }

  @media (min-width: 800px) {
    .workspace {
      grid-template-columns: minmax(280px, 340px) minmax(0, 1fr);
      grid-template-areas:
        'rail main'
        'rail log';
    }

    .rail {
      position: sticky;
      top: 0;
    }
  }

  @media (min-width: 1400px) {
    .workspace {
      grid-template-columns: minmax(300px, 360px) minmax(0, 1.4fr) minmax(360px, 1fr);
      grid-template-areas: 'rail main log';
    }

    .log-col {
      position: sticky;
      top: 0;
      --log-height: calc(100vh - 150px);
    }
  }

  // ── Settings strip removed ───────────────────────────────────────────────────

  // ── Report links removed ─────────────────────────────────────────────────────

  // ── Action bar ────────────────────────────────────────────────────────
  .action-bar {
    display: flex;
    flex-direction: column;
    gap: 8px;

    .btn {
      width: 100%;
      justify-content: center;
    }
  }

  .delete-note {
    margin: 0;
    font-size: 0.74rem;
    line-height: 1.4;
    color: var(--warning-color, #d97706);
  }

  .btn {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 10px 24px;
    border-radius: 10px;
    font-weight: 600;
    font-size: 0.9rem;
    cursor: pointer;
    border: none;
    transition: all 0.18s;
    letter-spacing: 0.02em;

    :global(svg) {
      width: 16px;
      height: 16px;
    }

    &:disabled {
      opacity: 0.4;
      cursor: not-allowed;
    }
  }

  .btn-primary {
    background: var(--accent-color);
    color: #fff;
    box-shadow: 0 4px 14px rgba(99, 102, 241, 0.35);

    &:hover:not(:disabled) {
      filter: brightness(1.1);
      box-shadow: 0 6px 20px rgba(99, 102, 241, 0.45);
      transform: translateY(-1px);
    }

    &:active:not(:disabled) {
      transform: translateY(0);
    }
  }

  .btn-danger {
    background: var(--danger-color);
    color: #fff;
    box-shadow: 0 4px 14px rgba(239, 68, 68, 0.3);

    &:hover {
      filter: brightness(1.1);
      box-shadow: 0 6px 20px rgba(239, 68, 68, 0.4);
      transform: translateY(-1px);
    }
  }

  // ── Icon buttons ─────────────────────────────────────────────────────
  .icon-btn {
    background: transparent;
    border: 1px solid var(--border-color);
    color: var(--text-secondary);
    cursor: pointer;
    padding: 7px;
    border-radius: 8px;
    display: flex;
    align-items: center;
    transition: all 0.15s;

    :global(svg) {
      width: 16px;
      height: 16px;
    }

    &:hover {
      background: var(--bg-hover-panel);
      border-color: var(--accent-color);
      color: var(--text-primary);
    }

    &:disabled {
      opacity: 0.4;
      cursor: not-allowed;
    }
  }
</style>
