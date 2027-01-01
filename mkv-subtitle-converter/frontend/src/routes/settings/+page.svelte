<script lang="ts">
  import Monitor from '@lucide/svelte/icons/monitor';
  import Sun from '@lucide/svelte/icons/sun';
  import Moon from '@lucide/svelte/icons/moon';
  import ArrowLeft from '@lucide/svelte/icons/arrow-left';
  import { config, resetConfigToDefaults, isConfigDefault } from '#lib/stores/config.svelte.ts';
  import { isConflict } from '#lib/stores/shortcuts.svelte.ts';
  import { toast } from '#lib/stores/toast.svelte.ts';
  import ConfirmationModal from '#lib/components/ConfirmationModal.svelte';
  import {
    CMD_GET_HISTORY_COUNT,
    CMD_CLEAR_PROCESSING_HISTORY,
    UI_STRINGS
  } from '#lib/constants.ts';
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { isPermissionGranted, requestPermission } from '@tauri-apps/plugin-notification';

  let showResetConfirm = $state(false);
  let showHistoryConfirm = $state(false);
  let editingShortcut: string | null = $state(null);
  let historyCount = $state<number>(0);

  onMount(async () => {
    try {
      historyCount = await invoke<number>(CMD_GET_HISTORY_COUNT);
    } catch (e) {
      console.error('Failed to get history count', e);
    }
  });

  async function handleNotificationToggle(e: Event) {
    const target = e.target as HTMLInputElement;
    if (target.checked) {
      const granted = await isPermissionGranted();
      if (!granted) {
        const permission = await requestPermission();
        if (permission !== 'granted') {
          target.checked = false;
          config.notifications = false;
          toast.warning('Notification permission denied.');
          return;
        }
      }
      config.notifications = true;
    } else {
      config.notifications = false;
    }
  }

  async function handleClearHistory() {
    try {
      await invoke(CMD_CLEAR_PROCESSING_HISTORY);
      historyCount = await invoke<number>(CMD_GET_HISTORY_COUNT);
      toast.success('Processing history cleared.');
    } catch (e) {
      toast.error('Failed to clear history: ' + e);
    } finally {
      showHistoryConfirm = false;
    }
  }

  const shortcutDescriptions: Record<string, string> = {
    addFolder: 'Add folder to queue',
    startConversion: 'Start conversion',
    stopConversion: 'Stop conversion',
    resetQueue: 'Reset / clear queue',
    openAbout: 'Open About',
    openSettings: 'Open Settings',
    moveQueueUp: 'Move folder up in queue',
    moveQueueDown: 'Move folder down in queue'
  };

  function captureKey(e: KeyboardEvent, id: string) {
    e.preventDefault();
    e.stopPropagation();

    // Ignore isolated modifier presses
    if (['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) return;

    // Build the string
    let parts = [];
    if (e.ctrlKey) parts.push('Ctrl');
    if (e.metaKey) parts.push('Meta');
    if (e.shiftKey) parts.push('Shift');
    if (e.altKey) parts.push('Alt');

    // Capitalize key gracefully
    let keyName = e.key;
    if (keyName === ' ') keyName = 'Space';
    else if (keyName.length === 1) keyName = keyName.toLowerCase();

    parts.push(keyName);
    const newPattern = parts.join('+');

    // Check for Escape to cancel
    if (
      e.key === 'Escape' &&
      !e.ctrlKey &&
      !e.metaKey &&
      !e.shiftKey &&
      !e.altKey &&
      id !== 'stopConversion'
    ) {
      editingShortcut = null;
      return;
    }

    if (isConflict(newPattern, id, config.shortcuts)) {
      toast.error(`Shortcut ${newPattern} is already in use!`);
      return;
    }

    config.shortcuts[id] = newPattern;
    editingShortcut = null;
  }

  function handleReset() {
    resetConfigToDefaults();
    showResetConfirm = false;
    toast.success('Settings reset to defaults');
  }
</script>

<svelte:head>
  <title>Settings - MKV Subtitle Extractor Converter</title>
</svelte:head>

<main class="page">
  <div class="header">
    <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -->
    <a href="/" class="back-link">
      <ArrowLeft />
      Back to Home
    </a>
    <h1>Settings</h1>
  </div>

  <div class="scrollable-content">
    <section class="settings-section">
      <h2>Appearance</h2>
      <div class="theme-selector">
        <label class="theme-option" class:active={config.theme === 'system'}>
          <input type="radio" name="theme" value="system" bind:group={config.theme} />
          <span class="icon"><Monitor size={24} /></span>
          <span class="label">System</span>
        </label>
        <label class="theme-option" class:active={config.theme === 'light'}>
          <input type="radio" name="theme" value="light" bind:group={config.theme} />
          <span class="icon"><Sun size={24} /></span>
          <span class="label">Light</span>
        </label>
        <label class="theme-option" class:active={config.theme === 'dark'}>
          <input type="radio" name="theme" value="dark" bind:group={config.theme} />
          <span class="icon"><Moon size={24} /></span>
          <span class="label">Dark</span>
        </label>
      </div>
    </section>

    <section class="settings-section">
      <h2>Conversion Defaults</h2>
      <p class="description">
        These are the options the main screen starts with. Changing them here or on the main screen
        is the same setting.
      </p>

      <strong class="subheading" id="default-mode-label">Subtitle source</strong>
      <div class="theme-selector" role="radiogroup" aria-labelledby="default-mode-label">
        {#each ['embedded', 'loose', 'both'] as const as m (m)}
          <label class={['theme-option', { active: config.conversion_mode === m }]}>
            <input type="radio" name="default-mode" value={m} bind:group={config.conversion_mode} />
            <span class="label">{UI_STRINGS.mode[m].label}</span>
          </label>
        {/each}
      </div>

      <strong class="subheading" id="default-collision-label">
        If the .ass file already exists
      </strong>
      <div class="theme-selector" role="radiogroup" aria-labelledby="default-collision-label">
        {#each ['skip', 'overwrite', 'keepBoth'] as const as p (p)}
          <label class={['theme-option', { active: config.collision_policy === p }]}>
            <input
              type="radio"
              name="default-collision"
              value={p}
              bind:group={config.collision_policy}
            />
            <span class="label">{UI_STRINGS.collision[p].label}</span>
          </label>
        {/each}
      </div>

      {#if config.conversion_mode !== 'embedded'}
        <label class="toggle-label" for="delete-source-toggle">
          <div class="toggle-control">
            <input
              id="delete-source-toggle"
              type="checkbox"
              bind:checked={config.delete_source_srt}
              class="toggle-input"
            />
            <span class="toggle-track"></span>
          </div>
          <span class="toggle-text">
            <strong>{UI_STRINGS.deleteSource.label}</strong>
            <span>{UI_STRINGS.deleteSource.description}</span>
          </span>
        </label>
      {/if}
    </section>

    <section class="settings-section">
      <h2>Processing Options</h2>

      <label class="toggle-label" for="recursive-toggle">
        <div class="toggle-control">
          <input
            id="recursive-toggle"
            type="checkbox"
            bind:checked={config.recursive}
            class="toggle-input"
          />
          <span class="toggle-track"></span>
        </div>
        <span class="toggle-text">
          <strong>Recursive scan</strong>
          <span>Include subdirectories when processing folders</span>
        </span>
      </label>

      <label class="toggle-label" for="save-queue-toggle">
        <div class="toggle-control">
          <input
            id="save-queue-toggle"
            type="checkbox"
            bind:checked={config.save_queue_list}
            class="toggle-input"
          />
          <span class="toggle-track"></span>
        </div>
        <span class="toggle-text">
          <strong>Remember queue</strong>
          <span>Restore folders in your queue on next launch</span>
        </span>
      </label>

      <label class="toggle-label" for="notifications-toggle">
        <div class="toggle-control">
          <input
            id="notifications-toggle"
            type="checkbox"
            checked={config.notifications}
            onchange={handleNotificationToggle}
            class="toggle-input"
          />
          <span class="toggle-track"></span>
        </div>
        <span class="toggle-text">
          <strong>Desktop Notifications</strong>
          <span>Receive alerts when conversions finish</span>
        </span>
      </label>

      <div class="slider-group">
        <div class="slider-header">
          <strong>Parallel File Processing</strong>
          <span class="slider-value">
            {config.concurrency} worker{config.concurrency > 1 ? 's' : ''}
          </span>
        </div>
        <span class="slider-desc">
          Number of files to process simultaneously. Higher values use more CPU and disk I/O.
        </span>
        <input type="range" min="1" max="8" bind:value={config.concurrency} class="slider-input" />
      </div>

      <button
        class="btn btn-danger btn-outline mt-4"
        onclick={() => (showResetConfirm = true)}
        disabled={isConfigDefault()}
      >
        Reset to Defaults
      </button>
    </section>

    <section class="settings-section">
      <h2>Data Management</h2>
      <div class="slider-group">
        <div class="slider-header">
          <strong>Database History</strong>
          <span class="slider-value">{historyCount} records</span>
        </div>
        <span class="slider-desc">Number of files recorded in processing history.</span>
        <button
          class="btn btn-danger btn-outline mt-4 fit-width"
          onclick={() => (showHistoryConfirm = true)}
          disabled={historyCount === 0}
        >
          Clear History
        </button>
      </div>
    </section>

    <section class="settings-section">
      <h2>Keyboard Shortcuts</h2>
      <p class="description">Customize the keyboard shortcuts for controlling the application.</p>

      <div class="shortcut-list">
        {#each Object.entries(config.shortcuts) as [id, pattern], i (id)}
          <div
            class={['shortcut-row', { 'last-row': i === Object.keys(config.shortcuts).length - 1 }]}
          >
            <span class="shortcut-desc">{shortcutDescriptions[id] || id}:</span>
            {#if editingShortcut === id}
              <!-- svelte-ignore a11y_autofocus -->
              <input
                id="shortcut-capture-input"
                type="text"
                class="shortcut-input editing"
                value="Press keys..."
                readonly
                autofocus
                onkeydown={(e) => captureKey(e, id)}
                onblur={() => (editingShortcut = null)}
              />
            {:else}
              <button class="shortcut-btn" onclick={() => (editingShortcut = id)}>
                {pattern}
              </button>
            {/if}
          </div>
        {/each}
      </div>
    </section>
  </div>

  {#if showResetConfirm}
    <ConfirmationModal
      title="Reset to Defaults"
      message="Are you sure you want to reset all settings to their original values? This action cannot be undone."
      confirmLabel="Reset"
      dangerous={true}
      onConfirm={handleReset}
      onCancel={() => (showResetConfirm = false)}
    />
  {/if}

  {#if showHistoryConfirm}
    <ConfirmationModal
      title="Clear Database History"
      message="This will delete all records of previously processed files. All files in your queue will be re-processed on the next run. This cannot be undone."
      confirmLabel="Clear History"
      dangerous={true}
      onConfirm={handleClearHistory}
      onCancel={() => (showHistoryConfirm = false)}
    />
  {/if}
</main>

<style lang="scss">
  .fit-width {
    width: fit-content;
  }

  .shortcut-row.last-row {
    border-bottom: none;
    padding-bottom: 0;
  }

  .page {
    max-width: 860px;
    margin: 0 auto;
    padding: 24px 20px 0;
    display: flex;
    flex-direction: column;
    gap: 0;
    height: 100vh;
    overflow: hidden;
  }

  .header {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 12px;
    padding-bottom: 16px;
    margin-bottom: 24px;
    border-bottom: 1px solid var(--border-color);

    h1 {
      margin: 0;
      font-size: 1.5rem;
      color: var(--text-primary);
    }
  }

  .scrollable-content {
    flex: 1;
    overflow-y: auto;
    padding-bottom: 32px;
    display: flex;
    flex-direction: column;
    gap: 24px;
    padding-right: 8px; /* Give room for scrollbar */
    scrollbar-width: thin;
    scrollbar-color: var(--border-color) transparent;
  }

  .back-link {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--text-secondary);
    text-decoration: none;
    font-size: 0.9rem;
    font-weight: 500;
    transition: color 0.15s;
    width: fit-content;

    :global(svg) {
      width: 16px;
      height: 16px;
    }

    &:hover {
      color: var(--accent-color);
    }
  }

  .settings-section {
    display: flex;
    flex-direction: column;
    gap: 20px;
    background: var(--bg-panel);
    padding: 24px;
    border-radius: 12px;
    border: 1px solid var(--border-color);

    h2 {
      margin: 0;
      font-size: 1.1rem;
      color: var(--text-primary);
    }
  }

  .subheading {
    display: block;
    margin: 14px 0 8px;
    font-size: 0.85rem;
    color: var(--text-primary);
  }

  .description {
    margin: -10px 0 0 0;
    color: var(--text-secondary);
    font-size: 0.9rem;
  }

  .theme-selector {
    display: flex;
    gap: 12px;
  }

  .theme-option {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 16px;
    background: var(--bg-surface);
    border: 2px solid var(--border-color);
    border-radius: 8px;
    cursor: pointer;
    transition: all 0.2s;
    user-select: none;

    input {
      display: none;
    }

    .icon {
      display: inline-flex;
      font-size: 1.5rem;
      line-height: 1;
    }

    .label {
      font-size: 0.9rem;
      font-weight: 500;
      color: var(--text-primary);
    }

    &:hover {
      background: var(--bg-hover-panel);
      border-color: var(--border-color-hover, var(--text-secondary));
    }

    &.active {
      border-color: var(--accent-color);
      background: var(--bg-panel);
    }
  }

  .mt-4 {
    margin-top: 16px;
  }

  .btn-danger {
    background-color: transparent;
    color: #ef4444;
    border: 1px solid rgba(239, 68, 68, 0.4);
    padding: 8px 16px;
    border-radius: 6px;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.2s;

    &:hover:not(:disabled) {
      background-color: rgba(239, 68, 68, 0.1);
      border-color: #ef4444;
    }

    &:disabled {
      opacity: 0.5;
      cursor: not-allowed;
      border-color: rgba(239, 68, 68, 0.2);
    }
  }

  /* Toggles */
  .toggle-label {
    display: flex;
    align-items: center;
    gap: 16px;
    cursor: pointer;
    user-select: none;
    padding: 12px;
    background: var(--bg-surface);
    border-radius: 8px;
    border: 1px solid var(--border-color);
    transition: border-color 0.15s;

    &:hover {
      border-color: var(--accent-color);
    }

    &:has(input:disabled) {
      opacity: 0.5;
      cursor: not-allowed;
    }
  }

  .toggle-control {
    position: relative;
    flex-shrink: 0;
  }

  .toggle-input {
    position: absolute;
    opacity: 0;
    width: 0;
    height: 0;

    &:checked + .toggle-track {
      background: var(--accent-color);

      &::after {
        transform: translateX(20px);
      }
    }

    &:focus-visible + .toggle-track {
      box-shadow: 0 0 0 2px var(--accent-color);
    }
  }

  .toggle-track {
    display: block;
    width: 44px;
    height: 24px;
    background: var(--bg-panel);
    border: 1px solid var(--border-color);
    border-radius: 12px;
    transition: background 0.2s;
    position: relative;

    &::after {
      content: '';
      position: absolute;
      top: 3px;
      left: 3px;
      width: 16px;
      height: 16px;
      background: var(--text-secondary);
      border-radius: 50%;
      transition: transform 0.2s;
    }
  }

  .toggle-text {
    display: flex;
    flex-direction: column;

    strong {
      font-size: 0.9rem;
      font-weight: 600;
      color: var(--text-primary);
    }

    span {
      font-size: 0.8rem;
      color: var(--text-secondary);
    }
  }

  /* Sliders */
  .slider-group {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 16px;
    background: var(--bg-surface);
    border-radius: 8px;
    border: 1px solid var(--border-color);
  }

  .slider-header {
    display: flex;
    justify-content: space-between;
    align-items: center;

    strong {
      font-size: 0.9rem;
      font-weight: 600;
      color: var(--text-primary);
    }

    .slider-value {
      font-size: 0.85rem;
      font-weight: 700;
      color: var(--accent-color);
      background: var(--bg-panel);
      padding: 4px 8px;
      border-radius: 6px;
      border: 1px solid var(--border-color);
    }
  }

  .slider-desc {
    font-size: 0.8rem;
    color: var(--text-secondary);
    margin-bottom: 8px;
  }

  .slider-input {
    appearance: none;
    -webkit-appearance: none;
    width: 100%;
    height: 6px;
    background: var(--bg-panel);
    border: 1px solid var(--border-color);
    border-radius: 3px;
    outline: none;

    &::-webkit-slider-thumb {
      -webkit-appearance: none;
      appearance: none;
      width: 18px;
      height: 18px;
      border-radius: 50%;
      background: var(--accent-color);
      cursor: pointer;
      transition: transform 0.1s;
    }

    &::-webkit-slider-thumb:hover {
      transform: scale(1.1);
    }
  }

  .shortcut-list {
    display: flex;
    flex-direction: column;
    gap: 1rem;
  }

  .shortcut-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding-bottom: 1rem;
    border-bottom: 1px solid var(--border-color);

    .shortcut-desc {
      font-weight: 500;
      color: var(--text-primary);
    }
  }

  .shortcut-btn {
    background-color: var(--bg-body);
    border: 1px solid var(--border-color);
    color: var(--text-primary);
    padding: 0.5rem 1rem;
    border-radius: 4px;
    font-size: 0.9rem;
    font-family: 'JetBrains Mono', monospace;
    cursor: pointer;
    min-width: 120px;
    text-align: center;
    transition: border-color 0.15s;

    &:hover {
      border-color: var(--accent-color);
    }
  }

  .shortcut-input {
    background-color: var(--bg-body);
    border: 1px solid var(--accent-color);
    color: var(--text-primary);
    padding: 0.5rem 1rem;
    border-radius: 4px;
    font-size: 0.9rem;
    font-family: 'JetBrains Mono', monospace;
    min-width: 120px;
    text-align: center;
    outline: none;
  }
</style>
