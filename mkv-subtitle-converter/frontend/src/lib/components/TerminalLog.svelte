<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import Copy from '@lucide/svelte/icons/copy';
  import Save from '@lucide/svelte/icons/save';
  import { tick, untrack } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { save } from '@tauri-apps/plugin-dialog';
  import { toast } from '#lib/stores/toast.svelte.ts';
  import {
    CMD_READ_SESSION_LOG,
    CMD_CHECK_SESSION_LOG,
    CMD_SAVE_LOG_FILE
  } from '#lib/constants.ts';
  import LogLineView from './LogLineView.svelte';

  const LOG_FILE_SUFFIX = '.log';
  import { getLogClass } from '#lib/utils/logClassifier.ts';
  import { shortToolVersion } from '#lib/utils/version.ts';
  import { appState } from '#lib/stores/config.svelte.ts';

  interface Props {
    logs: string[];
    /** Number of lines trimmed before logs[0]; keeps each row's key stable. */
    logsDropped?: number;
    maxHeight?: string;
  }

  let { logs, logsDropped = 0, maxHeight = '300px' }: Props = $props();

  const ffmpegShort = $derived(shortToolVersion(appState.ffmpegVersion));
  const ffprobeShort = $derived(shortToolVersion(appState.ffprobeVersion));

  let containerEl: HTMLDivElement;
  let autoScroll = $state(true);
  let isAtTop = $state(true);
  let isAtBottom = $state(true);
  let copiedStatus = $state(false);
  let savedStatus = $state(false);

  // Auto-scroll to bottom whenever new logs arrive.
  $effect(() => {
    if (logs.length > 0) {
      if (untrack(() => autoScroll)) {
        tick().then(() => {
          if (containerEl) {
            containerEl.scrollTop = containerEl.scrollHeight;
          }
        });
      }
    }
  });

  function handleScroll() {
    if (!containerEl) return;
    const { scrollTop, scrollHeight, clientHeight } = containerEl;
    // If the user scrolled up more than 40px from the bottom, disable auto-scroll.
    isAtBottom = scrollHeight - scrollTop - clientHeight < 40;
    isAtTop = scrollTop < 10;
    autoScroll = isAtBottom;
  }

  function scrollToBottom() {
    if (containerEl) {
      containerEl.scrollTo({ top: containerEl.scrollHeight, behavior: 'smooth' });
    }
  }

  function scrollToTop() {
    if (containerEl) {
      containerEl.scrollTo({ top: 0, behavior: 'smooth' });
      autoScroll = false;
    }
  }

  async function copyTerminalLogs() {
    if (logs.length === 0) return;

    try {
      const fullLogText = await invoke<string>(CMD_READ_SESSION_LOG);
      if (!fullLogText) {
        toast.error('No session log found on disk to copy.');
        return;
      }
      await navigator.clipboard.writeText(fullLogText);
      copiedStatus = true;
      setTimeout(() => {
        copiedStatus = false;
      }, 2000);
    } catch (err) {
      toast.error(`Failed to copy logs: ${err}`);
    }
  }

  async function saveTerminalLogs() {
    if (logs.length === 0) return;
    try {
      const logExists = await invoke<boolean>(CMD_CHECK_SESSION_LOG);
      if (!logExists) {
        toast.error('No active session log found to save.');
        return;
      }

      const now = new Date();
      // Format: YYYYMMDD_HHMMSS
      const dateStr =
        now.getFullYear() +
        String(now.getMonth() + 1).padStart(2, '0') +
        String(now.getDate()).padStart(2, '0') +
        '_' +
        String(now.getHours()).padStart(2, '0') +
        String(now.getMinutes()).padStart(2, '0') +
        String(now.getSeconds()).padStart(2, '0');

      const defaultFilename = `mkv_subtitle_converter_${dateStr}.log`;

      const filePath = await save({
        defaultPath: defaultFilename,
        filters: [
          {
            name: 'Log Files',
            extensions: ['log']
          }
        ]
      });

      if (filePath) {
        // Some platforms do not add the extension the filter asks for, and the backend only writes
        // .log files.
        const logPath = filePath.toLowerCase().endsWith(LOG_FILE_SUFFIX)
          ? filePath
          : filePath + LOG_FILE_SUFFIX;
        await invoke(CMD_SAVE_LOG_FILE, { path: logPath });

        savedStatus = true;
        setTimeout(() => {
          savedStatus = false;
        }, 2000);
      }
    } catch (err) {
      toast.error(`Failed to save log: ${err}`);
    }
  }
</script>

<div class="terminal-container" style:height={maxHeight}>
  <div class="terminal-header-row">
    <h3>Real-time Output Pipeline Log</h3>
    <div class="version-chips">
      {#if ffmpegShort}<span class="chip" data-testid="chip-ffmpeg">FFmpeg {ffmpegShort}</span>{/if}
      {#if ffprobeShort}<span class="chip" data-testid="chip-ffprobe">
          FFprobe {ffprobeShort}
        </span>{/if}
    </div>
    {#if logs.length > 0}
      <div class="terminal-actions">
        <button
          class="icon-btn tooltip-left"
          class:success={savedStatus}
          onclick={saveTerminalLogs}
          aria-label="Export logs"
          data-tooltip={savedStatus ? 'Saved!' : 'Export logs'}
        >
          {#if savedStatus}
            <Check class="icon" strokeWidth={2.5} />
          {:else}
            <Save class="icon" />
          {/if}
        </button>
        <button
          class="icon-btn tooltip-left"
          class:success={copiedStatus}
          onclick={copyTerminalLogs}
          aria-label="Copy logs"
          data-tooltip={copiedStatus ? 'Copied!' : 'Copy logs'}
        >
          {#if copiedStatus}
            <Check class="icon" strokeWidth={2.5} />
          {:else}
            <Copy class="icon" />
          {/if}
        </button>
      </div>
    {/if}
  </div>
  <div
    class="terminal"
    bind:this={containerEl}
    onscroll={handleScroll}
    role="log"
    aria-live="polite"
    aria-label="Processing log output"
  >
    {#if logs.length === 0}
      <span class="log-placeholder">Output will appear here once processing starts…</span>
    {:else}
      {#each logs as line, i (logsDropped + i)}
        <div class="log-line {getLogClass(line)}"><LogLineView {line} /></div>
      {/each}
    {/if}
  </div>

  <div class="scroll-buttons">
    {#if !isAtTop && logs.length > 0}
      <button
        class="scroll-btn"
        onclick={scrollToTop}
        title="Scroll to top"
        aria-label="Scroll to top"
      >
        ↑
      </button>
    {/if}
    {#if !isAtBottom && logs.length > 0}
      <button
        class="scroll-btn"
        onclick={scrollToBottom}
        title="Scroll to latest"
        aria-label="Scroll to latest log entry"
      >
        ↓
      </button>
    {/if}
  </div>
</div>

<style lang="scss">
  .terminal-container {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    width: 100%;
    position: relative;
  }

  .terminal-header-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    flex-wrap: wrap;
    gap: 4px 0;
    min-height: 28px;
    padding: 0 4px;

    h3 {
      margin: 0;
      white-space: nowrap;
      font-size: 0.95rem;
      font-weight: 600;
      color: var(--text-primary);
    }
  }

  .version-chips {
    display: flex;
    gap: 6px;
    margin-right: auto;
    margin-left: 10px;
    flex-wrap: wrap;
  }

  .chip {
    font-size: 0.68rem;
    color: var(--text-secondary);
    background: var(--bg-surface);
    border: 1px solid var(--border-color);
    border-radius: 999px;
    padding: 2px 8px;
    white-space: nowrap;
  }

  .terminal-actions {
    display: flex;
    margin-left: auto;
    gap: 0.5rem;
    align-items: center;

    .icon-btn {
      background: transparent;
      border: 1px solid var(--border-color);
      color: var(--text-secondary);
      cursor: pointer;
      padding: 6px;
      border-radius: 6px;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      transition: all 0.15s;

      :global(.icon) {
        width: 16px;
        height: 16px;
      }

      &:hover {
        background: var(--bg-hover-panel);
        border-color: var(--accent-color);
        color: var(--text-primary);
      }

      &.success {
        color: #22c55e;
        border-color: rgba(34, 197, 94, 0.3);
        background: rgba(34, 197, 94, 0.1);
      }
    }
  }

  .terminal {
    background: var(--bg-terminal, #0d1117);
    border: 1px solid var(--border-color);
    border-radius: 8px;
    padding: 12px 14px;
    font-family: 'JetBrains Mono', 'Cascadia Code', 'Fira Code', 'Consolas', monospace;
    font-size: 0.78rem;
    line-height: 1.7;
    color: var(--text-terminal, var(--text-secondary));
    overflow-y: auto;
    overflow-x: hidden;
    height: 100%;
    flex: 1;
    word-break: break-all;
    scrollbar-width: thin;
    scrollbar-color: var(--border-color) transparent;

    &::-webkit-scrollbar {
      width: 6px;
    }
    &::-webkit-scrollbar-thumb {
      background-color: var(--border-color);
      border-radius: 3px;
    }
  }

  .log-placeholder {
    color: var(--text-muted, #555);
    font-style: italic;
    font-size: 0.8rem;
  }

  .log-line {
    white-space: pre-wrap;
    word-break: break-word;
  }

  .log-error {
    color: var(--danger-color, #f87171);
  }
  .log-warn {
    color: var(--warning-color, #eab308);
  }
  .log-success {
    color: var(--success-color, #4ade80);
  }
  .log-header {
    color: var(--text-primary);
    font-weight: 500;
  }
  .log-info {
    color: var(--info-color, #60a5fa);
  }

  .scroll-buttons {
    position: absolute;
    bottom: 10px;
    right: 14px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .scroll-btn {
    background: var(--bg-surface);
    border: 1px solid var(--border-color);
    color: var(--text-secondary);
    border-radius: 50%;
    width: 28px;
    height: 28px;
    font-size: 0.9rem;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s;

    &:hover {
      background: var(--accent-color);
      color: #fff;
      border-color: var(--accent-color);
    }
  }
</style>
