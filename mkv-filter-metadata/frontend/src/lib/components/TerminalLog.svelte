<script lang="ts">
  import ArrowDown from '@lucide/svelte/icons/arrow-down';
  import ArrowUp from '@lucide/svelte/icons/arrow-up';
  import LogLineView from './LogLineView.svelte';
  import Check from '@lucide/svelte/icons/check';
  import Copy from '@lucide/svelte/icons/copy';
  import Save from '@lucide/svelte/icons/save';
  import { invoke } from '@tauri-apps/api/core';
  import { save } from '@tauri-apps/plugin-dialog';
  import { pipeline } from '#lib/stores/pipeline.svelte.ts';
  import { addToast } from '../stores/toast.svelte';
  import { getLogClass } from '../utils/logClassifier';
  import { formatError, type BackendError } from '../utils/formatError';
  import { TAURI_COMMANDS, UI_STRINGS } from '../constants';

  let copiedStatus = $state(false);
  let savedStatus = $state(false);
  let terminalEl = $state<HTMLElement | null>(null);
  let isAtTop = $state(true);
  let isAtBottom = $state(true);

  function handleScroll() {
    if (!terminalEl) return;
    const { scrollTop, scrollHeight, clientHeight } = terminalEl;
    isAtBottom = scrollHeight - scrollTop - clientHeight < 40;
    isAtTop = scrollTop < 10;
  }

  export function scrollToBottom(force = false) {
    if (terminalEl && (isAtBottom || force)) {
      terminalEl.scrollTop = terminalEl.scrollHeight;
    }
  }

  function handleScrollToBottom() {
    isAtBottom = true;
    if (terminalEl) {
      terminalEl.scrollTo({ top: terminalEl.scrollHeight, behavior: 'smooth' });
    }
  }

  function handleScrollToTop() {
    if (terminalEl) {
      terminalEl.scrollTo({ top: 0, behavior: 'smooth' });
    }
  }

  async function copyTerminalLogs() {
    /* v8 ignore next */
    if (pipeline.consoleLogs.length === 0) return;

    try {
      const fullLogText = await invoke<string>(TAURI_COMMANDS.READ_SESSION_LOG);
      if (!fullLogText) {
        addToast(UI_STRINGS.NO_SESSION_LOG, 'error');
        return;
      }
      await navigator.clipboard.writeText(fullLogText);
      copiedStatus = true;
      setTimeout(() => {
        copiedStatus = false;
      }, 2000);
    } catch (err) {
      const errMsg = formatError(err as BackendError);
      addToast(`${UI_STRINGS.COPY_LOGS_FAILED} ${errMsg}`, 'error');
    }
  }

  async function saveTerminalLogs() {
    /* v8 ignore next */
    if (pipeline.consoleLogs.length === 0) return;
    try {
      const logExists = await invoke<boolean>(TAURI_COMMANDS.CHECK_SESSION_LOG);
      if (!logExists) {
        addToast(UI_STRINGS.NO_ACTIVE_SESSION_LOG, 'error');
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

      const defaultFilename = `${UI_STRINGS.LOG_FILE_PREFIX}${dateStr}.log`;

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
        await invoke<void>(TAURI_COMMANDS.SAVE_LOG_FILE, { path: filePath });

        savedStatus = true;
        setTimeout(() => {
          savedStatus = false;
        }, 2000);
      }
    } catch (err) {
      const errMsg = formatError(err as BackendError);
      addToast(`${UI_STRINGS.SAVE_LOG_FAILED} ${errMsg}`, 'error');
    }
  }
</script>

<div class="terminal-container">
  <div class="terminal-header-row">
    <h3>{UI_STRINGS.REALTIME_OUTPUT_LOG_TITLE}</h3>
    {#if pipeline.consoleLogs.length > 0}
      <div class="terminal-actions">
        <button
          class="copy-logs-btn {savedStatus ? 'copied' : ''}"
          onclick={saveTerminalLogs}
          aria-label={UI_STRINGS.EXPORT_LOGS}
          data-tooltip={savedStatus ? UI_STRINGS.SAVED : UI_STRINGS.EXPORT_LOGS}
        >
          {#if savedStatus}
            <Check />
          {:else}
            <Save />
          {/if}
        </button>
        <button
          class="copy-logs-btn {copiedStatus ? 'copied' : ''}"
          onclick={copyTerminalLogs}
          aria-label={UI_STRINGS.COPY_LOGS}
          data-tooltip={copiedStatus ? UI_STRINGS.COPIED : UI_STRINGS.COPY_LOGS}
        >
          {#if copiedStatus}
            <Check />
          {:else}
            <Copy />
          {/if}
        </button>
      </div>
    {/if}
  </div>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <!-- The log scrolls, so keyboard users need to focus it to read earlier lines. -->
  <div
    bind:this={terminalEl}
    id="terminal-shell"
    class="terminal-shell"
    onscroll={handleScroll}
    role="log"
    tabindex="0"
    aria-label="Processing log"
    aria-live="polite"
    aria-atomic="false"
  >
    {#each pipeline.consoleLogs as log (log.id)}
      <div class="log-line {getLogClass(log.text)}"><LogLineView line={log.text} /></div>
    {:else}
      <div class="empty-log-msg">{UI_STRINGS.LOGS_WILL_APPEAR}</div>
    {/each}
  </div>

  <div class="scroll-buttons">
    {#if !isAtTop && pipeline.consoleLogs.length > 0}
      <button
        class="scroll-btn"
        onclick={handleScrollToTop}
        title={UI_STRINGS.SCROLL_TO_TOP}
        aria-label={UI_STRINGS.SCROLL_TO_TOP}
      >
        <ArrowUp size={16} />
      </button>
    {/if}
    {#if !isAtBottom && pipeline.consoleLogs.length > 0}
      <button
        class="scroll-btn"
        onclick={handleScrollToBottom}
        title={UI_STRINGS.SCROLL_TO_LATEST}
        aria-label={UI_STRINGS.SCROLL_TO_LATEST}
      >
        <ArrowDown size={16} />
      </button>
    {/if}
  </div>
</div>

<style lang="scss">
  .terminal-container {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    height: 350px;
    flex-shrink: 0;
    position: relative;

    /* With side-by-side columns the log fills the column height instead of leaving it empty. */
    @media (min-width: 800px) {
      height: auto;
      min-height: 350px;
      flex: 1 1 auto;
    }
  }

  .terminal-header-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    height: 24px;

    h3 {
      margin: 0;
      font-size: 0.95rem;
      font-weight: 500;
    }
  }

  .terminal-actions {
    display: flex;
    gap: 0.5rem;
    align-items: center;
  }

  .copy-logs-btn {
    position: relative;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    background: transparent;
    border: 1px solid var(--border-color);
    border-radius: 8px;
    width: 26px;
    height: 26px;
    color: var(--text-secondary);
    cursor: pointer;
    padding: 0;
    transition: all 0.15s ease-in-out;

    &:hover {
      background-color: var(--bg-hover-panel);
      color: var(--text-primary);
    }
    &:active {
      transform: scale(0.92);
    }
    &.copied {
      color: var(--text-primary);
      border-color: var(--text-secondary);
    }
    :global(svg) {
      display: block;
      width: 14px;
      height: 14px;
      stroke: currentColor;
    }

    &::before {
      content: attr(data-tooltip);
      position: absolute;
      right: 0;
      top: calc(100% + 6px);
      transform: translateY(-4px);
      z-index: 99;
      background-color: var(--bg-surface);
      color: var(--text-primary);
      border: 1px solid var(--border-color);
      padding: 0.25rem 0.5rem;
      border-radius: 8px;
      font-size: 0.75rem;
      font-weight: 500;
      font-family:
        system-ui,
        -apple-system,
        sans-serif;
      white-space: nowrap;
      opacity: 0;
      pointer-events: none;
      box-shadow: 0 3px 8px rgba(0, 0, 0, 0.15);
      transition:
        opacity 0.12s ease,
        transform 0.12s ease;
    }

    &:hover::before,
    &.copied::before {
      opacity: 1;
      transform: translateY(0);
    }
  }

  .terminal-shell {
    background-color: var(--terminal-bg);
    color: var(--terminal-text);
    font-family: monospace;
    padding: 0.75rem;
    border-radius: 10px;
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    font-size: 0.85rem;
    border: 1px solid var(--border-color);
    box-sizing: border-box;
  }

  .log-line {
    margin-bottom: 0.25rem;
    white-space: pre-wrap;
    word-break: break-all;
    text-align: left;
  }

  .log-error {
    color: var(--danger-color);
    font-weight: 600;
  }
  .log-warning {
    color: var(--warning-color);
  }
  .log-success {
    color: var(--success-color);
  }
  .log-info {
    color: var(--info-color);
  }

  .empty-log-msg {
    color: var(--text-secondary);
    font-style: italic;
    opacity: 0.5;
    text-align: center;
    padding-top: 4rem;
  }

  .scroll-buttons {
    position: absolute;
    bottom: 12px;
    right: 22px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    z-index: 50;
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
