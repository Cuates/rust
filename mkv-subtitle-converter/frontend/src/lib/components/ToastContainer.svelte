<script lang="ts">
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import CircleX from '@lucide/svelte/icons/circle-x';
  import Info from '@lucide/svelte/icons/info';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import X from '@lucide/svelte/icons/x';
  import { fade, fly } from 'svelte/transition';
  import { toastState, removeToast } from '#lib/stores/toast.svelte.ts';
</script>

<div class="toast-container" aria-live="polite" aria-atomic="false">
  {#each toastState.toasts as toast (toast.id)}
    <div
      class="toast toast-{toast.type}"
      role="alert"
      in:fly={{ y: 20, duration: 300 }}
      out:fade={{ duration: 200 }}
    >
      <div class="toast-icon">
        {#if toast.type === 'success'}
          <CircleCheck strokeWidth={2.5} />
        {:else if toast.type === 'error'}
          <CircleX strokeWidth={2.5} />
        {:else if toast.type === 'warning'}
          <TriangleAlert strokeWidth={2.5} />
        {:else}
          <Info strokeWidth={2.5} />
        {/if}
      </div>

      <p class="toast-message">{toast.message}</p>

      <button
        class="toast-close"
        onclick={() => removeToast(toast.id)}
        aria-label="Dismiss notification"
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
    gap: 10px;
    z-index: 9999;
    pointer-events: none;
  }

  .toast {
    pointer-events: auto;
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 14px 16px;
    background: var(--bg-surface);
    border: 1px solid var(--border-color);
    border-radius: 10px;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.3);
    backdrop-filter: blur(10px);
    width: max-content;
    max-width: 380px;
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
      border-radius: 10px 0 0 10px;
    }
  }

  .toast-success::before {
    background-color: var(--success-color);
  }
  .toast-success .toast-icon {
    color: var(--success-color);
  }

  .toast-error::before {
    background-color: var(--danger-color);
  }
  .toast-error .toast-icon {
    color: var(--danger-color);
  }

  .toast-warning::before {
    background-color: var(--warning-color);
  }
  .toast-warning .toast-icon {
    color: var(--warning-color);
  }

  .toast-info::before {
    background-color: var(--info-color);
  }
  .toast-info .toast-icon {
    color: var(--info-color);
  }

  .toast-icon {
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    margin-top: 2px;

    :global(svg) {
      width: 18px;
      height: 18px;
    }
  }

  .toast-message {
    flex: 1;
    font-size: 0.875rem;
    line-height: 1.5;
    word-break: break-word;
    margin: 0;
  }

  .toast-close {
    background: transparent;
    border: none;
    color: var(--text-secondary);
    cursor: pointer;
    padding: 2px;
    margin: -2px -2px 0 0;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 4px;
    transition: all 0.15s;
    flex-shrink: 0;

    &:hover {
      background-color: var(--bg-hover-panel);
      color: var(--text-primary);
    }

    :global(svg) {
      width: 15px;
      height: 15px;
    }
  }
</style>
