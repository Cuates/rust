<script lang="ts">
  import Monitor from '@lucide/svelte/icons/monitor';
  import Moon from '@lucide/svelte/icons/moon';
  import Sun from '@lucide/svelte/icons/sun';
  import type { Component } from 'svelte';
  import { config } from '#lib/stores/config.svelte.ts';

  const OPTIONS: ReadonlyArray<{
    value: 'system' | 'light' | 'dark';
    label: string;
    icon: Component;
  }> = [
    { value: 'system', label: 'System', icon: Monitor },
    { value: 'light', label: 'Light', icon: Sun },
    { value: 'dark', label: 'Dark', icon: Moon }
  ];
</script>

<div class="theme-toggle" role="radiogroup" aria-label="Theme">
  {#each OPTIONS as opt (opt.value)}
    {@const Icon = opt.icon}
    <button
      type="button"
      role="radio"
      aria-checked={config.theme === opt.value}
      aria-label={opt.label}
      title="{opt.label} theme"
      class:active={config.theme === opt.value}
      onclick={() => (config.theme = opt.value)}
    >
      <Icon size={15} />
    </button>
  {/each}
</div>

<style lang="scss">
  .theme-toggle {
    display: inline-flex;
    padding: 2px;
    gap: 2px;
    border: 1px solid var(--border-color);
    border-radius: 8px;

    button {
      display: flex;
      align-items: center;
      padding: 5px;
      border: none;
      border-radius: 6px;
      background: transparent;
      color: var(--text-secondary);
      cursor: pointer;
      transition: all 0.15s;

      &:hover {
        color: var(--text-primary);
        background: var(--bg-hover-panel);
      }

      &.active {
        color: var(--accent-color);
        background: var(--bg-hover-panel);
      }
    }
  }
</style>
