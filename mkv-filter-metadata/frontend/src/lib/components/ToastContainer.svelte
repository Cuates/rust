<script lang="ts">
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import CircleX from '@lucide/svelte/icons/circle-x';
  import Info from '@lucide/svelte/icons/info';
  import TriangleExclamationPoint from '@lucide/svelte/icons/triangle-exclamation-point';
  import X from '@lucide/svelte/icons/x';
  import { fade, fly } from 'svelte/transition';
  import { toastState, removeToast } from '../stores/toast.svelte';
</script>

<div class="toast-container" aria-live="polite">
  {#each toastState.toasts as toast (toast.id)}
    <div
      class="toast toast-{toast.type}"
      /* v8 ignore start */
      in:fly={{ y: 20, duration: 300 }}
      out:fade={{ duration: 200 }}
      /* v8 ignore stop */
    >
      <div class="toast-icon {toast.type}">
        {#if toast.type === 'success'}
          <CircleCheck />
        {:else if toast.type === 'error'}
          <CircleX />
        {:else if toast.type === 'warning'}
          <TriangleExclamationPoint />
        {:else}
          <Info />
        {/if}
      </div>
      <div class="toast-message">
        {toast.message}
      </div>
      <button
        class="toast-close"
        onclick={() => removeToast(toast.id)}
        aria-label="Close notification"
      >
        <X />
      </button>
    </div>
  {/each}
</div>

<style lang="scss">
  .toast-container {
    position: fixed;
    bottom: 24px;
    right: 24px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    z-index: 9999;
    pointer-events: none; // let clicks pass through container
  }

  .toast {
    pointer-events: auto; // catch clicks on the actual toast
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 14px 16px;
    background: var(--bg-surface);
    border: 1px solid var(--border-color);
    border-radius: 12px;
    box-shadow: 0 10px 25px rgba(0, 0, 0, 0.2);
    backdrop-filter: blur(8px);
    width: max-content;
    max-width: 350px;
    color: var(--text-primary);
    position: relative;
    overflow: hidden;

    &::before {
      content: '';
      position: absolute;
      left: 0;
      top: 0;
      bottom: 0;
      width: 4px;
    }
  }

  .toast-success {
    &::before {
      background-color: var(--success-color);
    }
    .toast-icon {
      color: var(--success-color);
    }
  }

  .toast-error {
    &::before {
      background-color: var(--danger-color);
    }
    .toast-icon {
      color: var(--danger-color);
    }
  }

  .toast-warning {
    &::before {
      background-color: var(--warning-color);
    }
    .toast-icon {
      color: var(--warning-color);
    }
  }

  .toast-info {
    &::before {
      background-color: var(--accent-color);
    }
    .toast-icon {
      color: var(--accent-color);
    }
  }

  .toast-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    margin-top: 2px;
    :global(svg) {
      width: 20px;
      height: 20px;
    }
  }

  .toast-message {
    flex-grow: 1;
    font-size: 0.9rem;
    line-height: 1.4;
    word-break: break-word;
  }

  .toast-close {
    background: transparent;
    border: none;
    color: var(--text-secondary);
    cursor: pointer;
    padding: 2px;
    margin: -2px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 8px;
    transition: all 0.2s;
    flex-shrink: 0;

    &:hover {
      background-color: var(--bg-hover-panel);
      color: var(--text-primary);
    }

    :global(svg) {
      width: 16px;
      height: 16px;
    }
  }
</style>
