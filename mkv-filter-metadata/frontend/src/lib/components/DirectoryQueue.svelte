<script lang="ts">
  import type { Attachment } from 'svelte/attachments';
  import { buildHistoryOptions } from '../utils/historyOptions';
  import Check from '@lucide/svelte/icons/check';
  import Folder from '@lucide/svelte/icons/folder';
  import SkipForward from '@lucide/svelte/icons/skip-forward';
  import Trash from '@lucide/svelte/icons/trash';
  import TriangleExclamationPoint from '@lucide/svelte/icons/triangle-exclamation-point';
  import X from '@lucide/svelte/icons/x';
  import { open as openDialog } from '@tauri-apps/plugin-dialog';
  import { invoke } from '@tauri-apps/api/core';
  import { join } from '@tauri-apps/api/path';
  import { config } from '../stores/config.svelte';
  import { pipeline, emitLog } from '../stores/pipeline.svelte';
  import { addToast } from '../stores/toast.svelte';
  import { formatBytes, pillFilesSuffix } from '../utils/formatters';
  import { TAURI_COMMANDS, UI_STRINGS, UI_CONSTANTS, DOM_EVENTS } from '../constants';
  import { DirectoryStatsSchema } from '#lib/types.ts';
  import type { DirectoryStats } from '#lib/types.ts';

  let { isDraggingOS = false } = $props();

  let isDragging = $state(false);
  let pointerDraggingIndex = $state<number | null>(null);
  let pointerStartY = $state(0);
  let pointerCurrentY = $state(0);
  let itemHeight = 44;
  let autoScrollDirection = 0;
  let autoScrollRAF: number | null = null;
  let queueBoxEl = $state<HTMLElement | null>(null);

  async function isFolder(path: string): Promise<boolean> {
    try {
      // An empty extension list scans nothing; only `exists` (a real folder) is used.
      const rawStats = await invoke<DirectoryStats>(TAURI_COMMANDS.GET_DIRECTORY_STATS, {
        dirPath: path,
        fileExtensions: '',
        recursive: false,
        options: buildHistoryOptions(config)
      });
      return DirectoryStatsSchema.parse(rawStats).exists;
    } catch {
      // If the check itself fails, keep the path; the queue marks missing folders anyway.
      return true;
    }
  }

  export async function handleDragDrop(paths: string[]) {
    const candidates = paths.filter((p) => !config.input_directories.includes(p));
    const checks = await Promise.all(candidates.map((p) => isFolder(p)));
    const folders = candidates.filter((_, i) => checks[i]);
    const refused = candidates.length - folders.length;
    if (refused > 0) {
      addToast(UI_STRINGS.DROPPED_NOT_FOLDER, 'warning');
    }
    const fresh = folders.filter((p) => !config.input_directories.includes(p));
    if (fresh.length > 0) {
      config.input_directories = [...config.input_directories, ...fresh];
    }
  }

  async function handleDirectoryBrowse() {
    try {
      const selectedPath = await openDialog({
        directory: true,
        multiple: true,
        title: 'Select Input Video Processing Directory'
      });
      if (selectedPath) {
        if (Array.isArray(selectedPath)) {
          const newPaths = selectedPath.filter((p) => !config.input_directories.includes(p));
          config.input_directories = [...config.input_directories, ...newPaths];
        } else {
          if (!config.input_directories.includes(selectedPath as string)) {
            config.input_directories = [...config.input_directories, selectedPath as string];
          }
        }
      }
    } catch (err) {
      addToast('Failed to access directory browser.', 'error');
      emitLog(`[ERROR] Directory browser access failure: ${err}`);
    }
  }

  function clearAllDirectories() {
    config.input_directories = [];
    pipeline.consoleLogs = [];
    pipeline.totalFilesCount = 0;
    pipeline.completedFilesCount = 0;
    pipeline.clearActiveFiles();
    pipeline.runningTimeFormatted = '0ms';
    pipeline.directoryStatuses = {};
    pipeline.directoryErrors = {};
    pipeline.currentActiveDirectory = null;
    pipeline.directoryStats = {};
    pipeline.hasProcessClicked = false;
  }

  function removeDirectory(index: number) {
    const updatedDirs = [...config.input_directories];
    updatedDirs.splice(index, 1);
    config.input_directories = updatedDirs;
    if (config.input_directories.length === 0) {
      clearAllDirectories();
    }
  }

  /** Alt+Up and Alt+Down move the focused queue entry, the keyboard way to reorder. */
  function handleItemKeydown(e: KeyboardEvent, index: number) {
    if (pipeline.processingActive || !e.altKey) return;
    const target = e.key === 'ArrowUp' ? index - 1 : e.key === 'ArrowDown' ? index + 1 : -1;
    if (target < 0 || target >= config.input_directories.length) return;
    e.preventDefault();
    const dirs = [...config.input_directories];
    [dirs[index], dirs[target]] = [dirs[target], dirs[index]];
    config.input_directories = dirs;
  }

  function handlePointerDown(e: PointerEvent, index: number) {
    if (pipeline.processingActive) return;
    if (
      (e.target as HTMLElement).closest('.remove-btn') ||
      (e.target as HTMLElement).closest('.open-folder-btn')
    )
      /* v8 ignore next */
      return;

    e.preventDefault();
    const target = e.currentTarget as HTMLElement;
    try {
      target.setPointerCapture(e.pointerId);
    } catch {
      /* ignore */
    }

    const rect = target.getBoundingClientRect();
    const gap = parseFloat(getComputedStyle(target.parentElement!).gap) || 0;
    itemHeight = rect.height + gap;
    pointerDraggingIndex = index;
    pointerStartY = e.clientY;
    pointerCurrentY = e.clientY;
    document.body.classList.add('is-dragging-queue');
  }

  async function openOutputFolder(dir: string) {
    try {
      const targetPath = await join(dir, 'processed_files');
      await invoke<void>(TAURI_COMMANDS.OPEN_FOLDER, { path: targetPath });
    } catch (err) {
      addToast(`Failed to open folder: ${err}`, 'error');
    }
  }

  function startAutoScroll() {
    if (autoScrollRAF !== null) return;
    function scrollStep() {
      /* v8 ignore start */
      if (pointerDraggingIndex === null || autoScrollDirection === 0) {
        stopAutoScroll();
        return;
      }
      if (!queueBoxEl) {
        stopAutoScroll();
        return;
      }
      /* v8 ignore stop */
      const speed = 2;
      const deltaScroll = autoScrollDirection * speed;
      const before = queueBoxEl.scrollTop;
      queueBoxEl.scrollTop += deltaScroll;
      const actualScroll = queueBoxEl.scrollTop - before;
      if (actualScroll !== 0) {
        pointerStartY -= actualScroll;
        checkSwapLogic();
      }
      autoScrollRAF = requestAnimationFrame(scrollStep);
    }
    autoScrollRAF = requestAnimationFrame(scrollStep);
  }

  function stopAutoScroll() {
    if (autoScrollRAF !== null) {
      cancelAnimationFrame(autoScrollRAF);
      autoScrollRAF = null;
    }
    autoScrollDirection = 0;
  }

  function checkSwapLogic() {
    if (pointerDraggingIndex === null) return;
    let deltaY = pointerCurrentY - pointerStartY;
    const threshold = itemHeight * 0.55;
    while (deltaY > threshold && pointerDraggingIndex < config.input_directories.length - 1) {
      const newDirs = [...config.input_directories];
      const temp = newDirs[pointerDraggingIndex];
      newDirs[pointerDraggingIndex] = newDirs[pointerDraggingIndex + 1];
      newDirs[pointerDraggingIndex + 1] = temp;
      config.input_directories = newDirs;
      pointerDraggingIndex++;
      pointerStartY += itemHeight;
      deltaY = pointerCurrentY - pointerStartY;
    }
    while (deltaY < -threshold && pointerDraggingIndex > 0) {
      const newDirs = [...config.input_directories];
      const temp = newDirs[pointerDraggingIndex];
      newDirs[pointerDraggingIndex] = newDirs[pointerDraggingIndex - 1];
      newDirs[pointerDraggingIndex - 1] = temp;
      config.input_directories = newDirs;
      pointerDraggingIndex--;
      pointerStartY -= itemHeight;
      deltaY = pointerCurrentY - pointerStartY;
    }
  }

  export function handleGlobalPointerMove(e: PointerEvent) {
    if (pointerDraggingIndex === null) return;
    let clampedY = e.clientY;
    if (queueBoxEl) {
      const rect = queueBoxEl.getBoundingClientRect();
      const scrollThreshold = 15;
      if (clampedY < rect.top) clampedY = rect.top;
      else if (clampedY > rect.bottom) clampedY = rect.bottom;
      if (e.clientY < rect.top + scrollThreshold) {
        autoScrollDirection = -1;
        startAutoScroll();
      } else if (e.clientY > rect.bottom - scrollThreshold) {
        autoScrollDirection = 1;
        startAutoScroll();
      } else {
        stopAutoScroll();
      }
    }
    pointerCurrentY = clampedY;
    checkSwapLogic();
  }

  export function handleGlobalPointerUp(e?: PointerEvent) {
    /* v8 ignore start */
    if (e && pointerDraggingIndex !== null) {
      const el = document.querySelector('.dragging-item') as HTMLElement;
      if (el) {
        try {
          el.releasePointerCapture(e.pointerId);
        } catch {
          /* ignore */
        }
      }
    }
    /* v8 ignore stop */
    pointerDraggingIndex = null;
    stopAutoScroll();
    document.body.classList.remove('is-dragging-queue');
  }

  function handleDragOver(e: DragEvent) {
    e.preventDefault();
    if (!pipeline.processingActive) isDragging = true;
  }

  function handleDragLeave(e: DragEvent) {
    e.preventDefault();
    isDragging = false;
  }

  let cachedDirectoryStats = $state<Record<string, DirectoryStats>>({});
  let lastExts = '';
  let lastRec = false;
  let lastHistoryClear = 0;
  let lastStatsRefresh = 0;
  let lastOptions = '';

  $effect(() => {
    const dirs = config.input_directories;
    const exts = config.file_extensions;
    const rec = config.recursive;
    const historyClear = pipeline.historyClearTimestamp;
    const statsRefresh = pipeline.statsRefreshCount;
    // Which files count as already processed depends on the processing settings.
    const options = buildHistoryOptions(config);
    const optionsKey = JSON.stringify(options);

    let forceRefetch = false;
    if (
      lastExts !== exts ||
      lastRec !== rec ||
      lastHistoryClear !== historyClear ||
      lastStatsRefresh !== statsRefresh ||
      lastOptions !== optionsKey
    ) {
      forceRefetch = true;
      lastStatsRefresh = statsRefresh;
      lastOptions = optionsKey;
      lastExts = exts;
      lastRec = rec;
      lastHistoryClear = historyClear;
    }

    dirs.forEach((dir) => {
      if (forceRefetch || !cachedDirectoryStats[dir]) {
        invoke<DirectoryStats>(TAURI_COMMANDS.GET_DIRECTORY_STATS, {
          dirPath: dir,
          fileExtensions: exts,
          recursive: rec,
          options
        })
          .then((rawStats) => {
            cachedDirectoryStats[dir] = DirectoryStatsSchema.parse(rawStats);
          })
          .catch((err) => {
            /* v8 ignore next */
            console.error('Failed to get dir stats', err);
          });
      }
    });

    for (const d of Object.keys(cachedDirectoryStats)) {
      if (!dirs.includes(d)) {
        delete cachedDirectoryStats[d];
      }
    }
  });

  let tooltipNode: HTMLElement | null = null;
  function createTooltipNode() {
    if (tooltipNode) return tooltipNode;
    tooltipNode = document.createElement('div');
    tooltipNode.className = 'global-queue-tooltip';

    // Allow hovering over the tooltip itself
    tooltipNode.addEventListener(DOM_EVENTS.MOUSE_ENTER, () => {
      if (tooltipNode) tooltipNode.classList.add('visible');
    });
    tooltipNode.addEventListener(DOM_EVENTS.MOUSE_LEAVE, () => {
      if (tooltipNode) {
        tooltipNode.classList.remove('visible');
        /* v8 ignore start */
        setTimeout(() => {
          if (tooltipNode && !tooltipNode.classList.contains('visible')) {
            tooltipNode.style.display = 'none';
          }
        }, UI_CONSTANTS.TOOLTIP_HIDE_DELAY_MS);
        /* v8 ignore stop */
      }
    });

    document.body.appendChild(tooltipNode);
    return tooltipNode;
  }

  function tooltipAttachment(getStats: () => DirectoryStats | undefined): Attachment<HTMLElement> {
    return (node) => {
      const handleEnter = () => {
        const stats = getStats();
        /* v8 ignore next */
        if (!stats) return;

        const tNode = createTooltipNode();
        tNode.innerHTML = '';

        if (stats.files.length === 0) {
          const p = document.createElement('p');
          p.className = 'tooltip-empty-msg';
          p.textContent = !stats.exists
            ? UI_STRINGS.DIRECTORY_NOT_FOUND
            : UI_STRINGS.NO_MATCHED_FILES;
          tNode.appendChild(p);
        } else {
          const ul = document.createElement('ul');
          ul.className = 'tooltip-file-list';
          for (const file of stats.files) {
            const li = document.createElement('li');
            li.className = 'tooltip-file-item';

            const nameSpan = document.createElement('span');
            nameSpan.className = 'file-name';
            nameSpan.textContent = file.name;

            const sizeSpan = document.createElement('span');
            sizeSpan.className = 'file-size';
            sizeSpan.textContent = formatBytes(file.size_bytes);

            li.appendChild(nameSpan);
            li.appendChild(sizeSpan);
            ul.appendChild(li);
          }
          tNode.appendChild(ul);
        }

        tNode.style.display = 'block';
        const rect = node.getBoundingClientRect();
        tNode.style.top = `${rect.bottom + UI_CONSTANTS.TOOLTIP_OFFSET_PX}px`;

        let left = rect.left + rect.width / 2;
        tNode.style.left = `${left}px`;
        tNode.style.transform = 'translateX(-50%)';

        requestAnimationFrame(() => {
          tNode.classList.add('visible');
          const tRect = tNode.getBoundingClientRect();
          const margin = UI_CONSTANTS.TOOLTIP_BOUNDARY_MARGIN;
          if (tRect.right > window.innerWidth - margin) {
            tNode.style.left = `${window.innerWidth - margin - tRect.width}px`;
            tNode.style.transform = 'none';
          } /* v8 ignore start */ else if (tRect.left < margin) {
            tNode.style.left = `${margin}px`;
            tNode.style.transform = 'none';
          }
          /* v8 ignore stop */
        });
      };

      const handleLeave = () => {
        if (tooltipNode) {
          tooltipNode.classList.remove('visible');
          /* v8 ignore start */
          setTimeout(() => {
            if (tooltipNode && !tooltipNode.classList.contains('visible')) {
              tooltipNode.style.display = 'none';
            }
          }, UI_CONSTANTS.TOOLTIP_HIDE_DELAY_MS);
          /* v8 ignore stop */
        }
      };

      node.addEventListener(DOM_EVENTS.MOUSE_ENTER, handleEnter);
      node.addEventListener(DOM_EVENTS.MOUSE_LEAVE, handleLeave);

      /* v8 ignore start */
      return () => {
        node.removeEventListener(DOM_EVENTS.MOUSE_ENTER, handleEnter);
        node.removeEventListener(DOM_EVENTS.MOUSE_LEAVE, handleLeave);
        if (tooltipNode) handleLeave();
      };
      /* v8 ignore stop */
    };
  }
</script>

<div class="row queue-header-row">
  <div class="queue-header">
    <label for="queue-box" title="Target Processing Queue ({config.input_directories.length})">
      Target Processing Queue <span class="queue-count-pill">
        {config.input_directories.length}
      </span>
    </label>
    <div class="queue-header-actions">
      {#if config.input_directories.length > 0}
        <button
          class="clear-queue-btn"
          onclick={clearAllDirectories}
          disabled={pipeline.processingActive}
          title="Clear entire queue"
          aria-label="Clear entire processing queue"
        >
          <Trash size={14} />
        </button>
      {/if}
      <button
        class="add-folder-btn"
        onclick={handleDirectoryBrowse}
        disabled={pipeline.processingActive}
        aria-label="Add folder to processing queue"
      >
        + Add Folder to Queue
      </button>
    </div>
  </div>
  <div
    bind:this={queueBoxEl}
    id="queue-box"
    class="queue-container {isDragging || isDraggingOS ? 'dragging' : ''}"
    ondragover={handleDragOver}
    ondragleave={handleDragLeave}
    ondrop={handleDragLeave}
    role="list"
    aria-label="Processing Queue List"
  >
    {#if config.input_directories.length === 0}
      <div class="empty-queue-msg">Drag & drop video folders here or click Add Folder...</div>
    {:else}
      {#each config.input_directories as dir, i (dir)}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
        <div
          class="queue-item {pointerDraggingIndex === i ? 'dragging-item' : ''} {pipeline
            .directoryStatuses[dir] === 'processing'
            ? 'status-processing'
            : ''} {pipeline.directoryStatuses[dir] === 'done' && !pipeline.directoryErrors[dir]
            ? 'status-done'
            : ''} {pipeline.directoryStatuses[dir] === 'done' && pipeline.directoryErrors[dir]
            ? 'status-warning'
            : ''} {pipeline.directoryStatuses[dir] === 'skipped'
            ? 'status-skipped'
            : ''} {pipeline.processingActive ? 'is-locked' : ''}"
          style={pointerDraggingIndex === i
            ? `transform: translateY(${
                i === 0 && pointerCurrentY - pointerStartY < 0
                  ? Math.max(pointerCurrentY - pointerStartY, -20)
                  : i === config.input_directories.length - 1 && pointerCurrentY - pointerStartY > 0
                    ? Math.min(pointerCurrentY - pointerStartY, 20)
                    : pointerCurrentY - pointerStartY
              }px); z-index: 10; position: relative;`
            : ''}
          onpointerdown={(e) => handlePointerDown(e, i)}
          onkeydown={(e) => handleItemKeydown(e, i)}
          role="listitem"
          tabindex="0"
          aria-label="{dir}. Press Alt and the up or down arrow to move it."
        >
          <div class="queue-item-line-1">
            <div class="queue-path-wrapper">
              {#if pipeline.directoryStatuses[dir] === 'processing' && pipeline.hasActiveFile(dir)}
                <div class="status-indicator processing" title="Processing...">
                  <svg class="spinner" viewBox="0 0 50 50">
                    <circle class="path" cx="25" cy="25" r="20" fill="none" stroke-width="5"
                    ></circle>
                  </svg>
                </div>
              {:else if pipeline.directoryStatuses[dir] === 'done'}
                {#if pipeline.directoryErrors[dir]}
                  <div class="status-indicator warning" title="Finished with warnings or errors">
                    <TriangleExclamationPoint size={20} />
                  </div>
                {:else}
                  <div class="status-indicator done" title="Finished successfully">
                    <Check size={20} />
                  </div>
                {/if}
              {:else if pipeline.directoryStatuses[dir] === 'skipped'}
                {#if pipeline.directoryStats[dir] && !pipeline.directoryStats[dir].exists}
                  <div class="status-indicator skipped" title="Skipped (Directory does not exist)">
                    <TriangleExclamationPoint size={20} />
                  </div>
                {:else}
                  <div class="status-indicator skipped" title="Skipped (Directory is empty)">
                    <SkipForward size={20} />
                  </div>
                {/if}
              {/if}
              <span class="queue-path" title={dir}>{dir}</span>
            </div>
            <div class="queue-actions">
              {#if pipeline.directoryStatuses[dir] === 'done'}
                <button
                  class="open-folder-btn"
                  onclick={() => openOutputFolder(dir)}
                  aria-label="Open processed files folder"
                  title="Open processed files folder"
                >
                  <Folder size={14} />
                </button>
              {/if}
              <button
                class="remove-btn"
                onclick={() => removeDirectory(i)}
                disabled={pipeline.processingActive}
                aria-label="Remove item from path processing queue"
                title="Remove directory from processing queue"
              >
                <X size={14} />
              </button>
            </div>
          </div>
          <div class="queue-item-line-2">
            {#if cachedDirectoryStats[dir]}
              <div class="pill-container">
                {#if pipeline.processingActive && pipeline.directoryStatuses[dir] === 'processing'}
                  <div
                    class="queue-pill queue-pill-interactive"
                    {@attach tooltipAttachment(
                      /* v8 ignore next 3 */ () => {
                        /* v8 ignore start */ return cachedDirectoryStats[dir]; /* v8 ignore stop */
                      }
                    )}
                  >
                    <span class="pill-text">
                      {pipeline.completedFilesPerDir[dir] || 0} / {cachedDirectoryStats[dir]
                        .file_count}{pillFilesSuffix(cachedDirectoryStats[dir].file_count)}
                    </span>
                  </div>
                {:else}
                  <div
                    class="queue-pill queue-pill-interactive"
                    {@attach tooltipAttachment(() => {
                      /* v8 ignore start */ return cachedDirectoryStats[dir]; /* v8 ignore stop */
                    })}
                  >
                    <span class="pill-text">
                      {cachedDirectoryStats[dir].file_count}{pillFilesSuffix(
                        cachedDirectoryStats[dir].file_count
                      )}
                    </span>
                  </div>
                {/if}
                <div class="queue-pill">
                  <span class="pill-text">
                    {formatBytes(cachedDirectoryStats[dir].total_size_bytes)}
                  </span>
                </div>
                {#if cachedDirectoryStats[dir].history_skipped_count > 0 && !['processing', 'done', 'error', 'warning'].includes(pipeline.directoryStatuses[dir] || 'pending')}
                  <div class="queue-pill queue-pill-skipped">
                    <span class="pill-text text-accent">
                      {cachedDirectoryStats[dir].history_skipped_count} skipped ({formatBytes(
                        cachedDirectoryStats[dir].history_skipped_bytes
                      )})
                    </span>
                  </div>
                {/if}
              </div>
            {/if}
          </div>
        </div>
      {/each}
    {/if}
  </div>
</div>

<style lang="scss">
  .queue-header-row {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
  }
  .queue-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 0.1rem;
    gap: 0.5rem;
    width: 100%;

    label {
      margin: 0;
      font-size: 0.85rem;
      font-weight: 600;
      color: var(--text-secondary);
      white-space: nowrap;
      flex-grow: 1;
      overflow: hidden;
      text-overflow: ellipsis;
      display: flex;
      align-items: center;
    }
  }

  .queue-count-pill {
    display: inline-block;
    padding: 0.1rem 0.5rem;
    border: 1px solid var(--border-color);
    border-radius: 9999px;
    font-size: 0.75rem;
    font-weight: 700;
    margin-left: 0.5rem;
    color: var(--text-primary);
    background-color: var(--bg-surface);
  }

  .queue-header-actions {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }

  .add-folder-btn {
    background-color: var(--bg-surface);
    color: var(--accent-color);
    border: 1px solid var(--accent-color);
    padding: 0.25rem 0.4rem;
    border-radius: 8px;
    font-size: 0.8rem;
    font-weight: 600;
    cursor: pointer;
    transition:
      background-color 0.15s ease,
      border-color 0.15s ease,
      color 0.15s ease,
      opacity 0.15s ease;
    white-space: nowrap;
    width: fit-content;
    display: inline-flex;
    align-items: center;
    justify-content: center;

    &:hover:not(:disabled) {
      background-color: var(--accent-color);
      color: white;
    }
    &:disabled {
      opacity: 0.5;
      cursor: not-allowed;
    }
  }

  .clear-queue-btn {
    background-color: var(--bg-surface);
    color: var(--text-secondary);
    border: 1px solid var(--border-color);
    padding: 0.25rem 0.4rem;
    border-radius: 8px;
    cursor: pointer;
    transition:
      background-color 0.15s ease,
      border-color 0.15s ease,
      color 0.15s ease,
      opacity 0.15s ease;
    display: inline-flex;
    align-items: center;
    justify-content: center;

    &:hover:not(:disabled) {
      background-color: #ff4d4d;
      color: white;
      border-color: #ff4d4d;
    }
    &:disabled {
      opacity: 0.5;
      cursor: not-allowed;
    }
  }

  .queue-container {
    background-color: var(--bg-canvas);
    border: 1px solid var(--border-color);
    border-radius: 10px;
    flex: 1;
    min-height: 164px;
    max-height: 35vh; /* Tier 1 constraint */
    overflow-y: auto;
    padding: 0.4rem;
    display: flex;
    flex-direction: column;
    gap: 0.4rem;
    transition:
      border-color 0.2s ease-in-out,
      background-color 0.2s ease-in-out,
      box-shadow 0.2s ease-in-out;

    @media (min-width: 800px) {
      max-height: 45vh; /* Tier 2 constraint */
    }

    @media (min-width: 1400px) {
      max-height: calc(100vh - 12rem);
    }

    &.dragging {
      border-color: var(--accent-color);
      background-color: rgba(59, 130, 246, 0.05);
      outline: 1px dashed var(--accent-color);
    }
  }

  .empty-queue-msg {
    padding: 0.6rem;
    font-size: 0.85rem;
    color: var(--text-secondary);
    font-style: italic;
    text-align: center;
    padding-top: 3.7rem;
    pointer-events: none;
  }

  .queue-item {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    background-color: var(--bg-surface);
    padding: 0.35rem 0.6rem;
    border-radius: 8px;
    border: 1px solid var(--border-color);
    transition:
      background-color 0.2s ease,
      opacity 0.2s ease;

    &:hover {
      cursor: grab;
    }
    &:active {
      cursor: grabbing;
    }
    &.is-locked {
      &:hover,
      &:active {
        cursor: default;
      }
    }
    &.dragging-item {
      opacity: 0.9;
      background-color: var(--border-color);
      box-shadow: 0 4px 12px rgba(0, 0, 0, 0.25);
    }
    &.status-processing {
      border-color: var(--accent-color);
      border-left: 3px solid var(--accent-color);
    }
    &.status-done {
      border-color: var(--success-color);
    }
    &.status-warning {
      border-color: var(--warning-color);
    }
    &.status-skipped {
      border-color: var(--text-secondary);
    }
  }

  .queue-item-line-1 {
    display: flex;
    justify-content: space-between;
    align-items: center;
    width: 100%;
    gap: 0.5rem;
  }

  .queue-item-line-2 {
    display: flex;
    width: 100%;
  }

  .queue-actions {
    display: flex;
    align-items: center;
    gap: 0.25rem;
  }

  .queue-path-wrapper {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    overflow: hidden;
    min-width: 0;
    flex-grow: 1;
  }

  .pill-container {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    margin-left: 2.2rem; /* Aligns roughly with the path text */
    cursor: default;
  }

  .queue-pill {
    display: inline-flex;
    align-items: center;
    padding: 0.15rem 0.6rem;
    border: 1px solid var(--border-color);
    border-radius: 9999px;
    background-color: transparent;
    transition: all 0.2s ease;
    cursor: default;

    .pill-text {
      font-size: 0.75rem;
      font-weight: 500;
      color: var(--text-secondary);
      white-space: nowrap;
    }

    &.queue-pill-interactive {
      cursor: help;
      &:hover {
        border-color: var(--accent-color);
        .pill-text {
          color: var(--text-primary);
        }
      }
    }
  }

  :global(body.is-dragging-queue) {
    cursor: grabbing !important;
    user-select: none !important;
    -webkit-user-select: none !important;
  }

  :global(body.is-dragging-queue *) {
    cursor: grabbing !important;
    user-select: none !important;
    -webkit-user-select: none !important;
  }

  :global {
    .global-queue-tooltip {
      display: none;
      position: absolute;
      z-index: 9999;
      background-color: #1a1a1a;
      border: 1px solid #333;
      border-radius: 10px;
      padding: 0.5rem;
      box-shadow: 0 4px 12px rgba(0, 0, 0, 0.4);
      opacity: 0;
      transition: opacity 0.15s ease-in-out;
      width: max-content;
      max-width: 90vw;
      pointer-events: auto;

      &.visible {
        opacity: 1;
      }

      .tooltip-empty-msg {
        color: #888;
        font-style: italic;
        margin: 0;
        padding: 0.2rem;
        font-size: 0.75rem;
        white-space: nowrap;
      }

      .tooltip-file-list {
        list-style: none;
        margin: 0;
        padding: 0;
        max-height: 200px;
        overflow-y: auto;
        display: flex;
        flex-direction: column;
        gap: 0.25rem;

        /* Custom scrollbar for tooltip */
        &::-webkit-scrollbar {
          width: 6px;
        }
        &::-webkit-scrollbar-track {
          background: transparent;
        }
        &::-webkit-scrollbar-thumb {
          background-color: #444;
          border-radius: 3px;
        }
      }

      .tooltip-file-item {
        display: flex;
        justify-content: space-between;
        align-items: center;
        gap: 1rem;
        font-size: 0.75rem;
        padding: 0.15rem 0;

        .file-name {
          color: #ddd;
          white-space: pre-wrap;
          word-wrap: break-word;
        }

        .file-size {
          color: #888;
          white-space: nowrap;
          font-variant-numeric: tabular-nums;
          flex-shrink: 0;
        }
      }
    }
  }

  .status-indicator {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    flex-shrink: 0;
    cursor: default;

    &.done {
      color: var(--success-color);
    }
    &.warning {
      color: var(--warning-color);
    }
    &.processing {
      color: var(--accent-color);
    }
    &.skipped {
      color: var(--text-secondary);
    }
  }

  .spinner {
    animation: rotate 2s linear infinite;
    width: 20px;
    height: 20px;

    .path {
      stroke: currentColor;
      stroke-linecap: round;
      animation: dash 1.5s ease-in-out infinite;
    }
  }

  @keyframes rotate {
    100% {
      transform: rotate(360deg);
    }
  }
  @keyframes dash {
    0% {
      stroke-dasharray: 1, 150;
      stroke-dashoffset: 0;
    }
    50% {
      stroke-dasharray: 90, 150;
      stroke-dashoffset: -35;
    }
    100% {
      stroke-dasharray: 90, 150;
      stroke-dashoffset: -124;
    }
  }

  .queue-path {
    font-size: 0.85rem;
    color: var(--text-primary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 0;
    flex: 0 1 auto;
  }

  .remove-btn,
  .open-folder-btn {
    background: none;
    border: none;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0.2rem;
    border-radius: 8px;
    transition:
      background-color 0.2s ease,
      border-color 0.2s ease,
      color 0.2s ease,
      opacity 0.2s ease;
  }

  .remove-btn {
    color: var(--text-secondary);
  }
  .remove-btn:hover:not(:disabled) {
    color: var(--danger-color);
    background-color: rgba(239, 68, 68, 0.1);
  }

  .open-folder-btn {
    color: var(--text-secondary);
  }
  .open-folder-btn:hover:not(:disabled) {
    color: var(--accent-color);
    background-color: rgba(59, 130, 246, 0.1);
  }

  .remove-btn:disabled,
  .open-folder-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  /* Static spacing and text rules that used to be inline styles (the CSP blocks inline styles). */
  .text-accent {
    color: var(--accent-color);
  }
</style>
