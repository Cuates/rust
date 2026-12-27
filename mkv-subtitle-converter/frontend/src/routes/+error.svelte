<script lang="ts">
  import { page } from '$app/state';
  import { load } from '@tauri-apps/plugin-store';
  import RotateCcw from '@lucide/svelte/icons/rotate-ccw';
  import RefreshCw from '@lucide/svelte/icons/refresh-cw';

  const CONFIG_FILE = 'config.json';

  let resetting = $state(false);
  let resetFailed = $state(false);

  function reload() {
    location.reload();
  }

  /** Clears the saved settings file, then reloads with the defaults. */
  async function resetSettings() {
    resetting = true;
    resetFailed = false;
    try {
      const store = await load(CONFIG_FILE, { autoSave: false, defaults: {} });
      await store.clear();
      await store.save();
      location.reload();
    } catch {
      resetFailed = true;
      resetting = false;
    }
  }
</script>

<main class="error-page" aria-labelledby="error-title">
  <h1 id="error-title">Something went wrong</h1>
  <p class="detail">{page.error?.message ?? 'The app could not show this page.'}</p>
  <p class="hint">
    Reloading often fixes it. If it keeps happening, reset your saved settings. Your converted files
    are not touched.
  </p>
  {#if resetFailed}
    <p class="failed" role="alert">The settings could not be reset. Close and reopen the app.</p>
  {/if}
  <div class="actions">
    <button type="button" class="btn primary" onclick={reload}>
      <RefreshCw size={16} aria-hidden="true" /> Reload
    </button>
    <button type="button" class="btn" onclick={resetSettings} disabled={resetting}>
      <RotateCcw size={16} aria-hidden="true" /> Reset settings
    </button>
  </div>
</main>

<style lang="scss">
  .error-page {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    min-height: 100vh;
    padding: 24px;
    text-align: center;
  }

  h1 {
    margin: 0;
    font-size: 1.4rem;
  }

  .detail {
    margin: 0;
    color: var(--text-secondary, var(--text-primary));
  }

  .hint {
    max-width: 420px;
    margin: 0;
    color: var(--text-muted);
  }

  .failed {
    margin: 0;
    color: var(--danger-color, #e5484d);
  }

  .actions {
    display: flex;
    gap: 8px;
    margin-top: 8px;
  }

  .btn {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 8px 14px;
    border: 1px solid var(--border-color);
    border-radius: 6px;
    background: transparent;
    color: var(--text-primary);
    font: inherit;
    cursor: pointer;

    &.primary {
      background: var(--accent-color);
      border-color: var(--accent-color);
      color: #fff;
    }

    &:disabled {
      opacity: 0.6;
      cursor: default;
    }
  }
</style>
