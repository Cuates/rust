<script lang="ts">
  import Sun from '@lucide/svelte/icons/sun';
  import Monitor from '@lucide/svelte/icons/monitor';
  import Moon from '@lucide/svelte/icons/moon';
  import type { ThemePreference } from './theme';

  let {
    value,
    disabled = false,
    onchange
  }: {
    value: ThemePreference;
    disabled?: boolean;
    onchange: (value: ThemePreference) => void;
  } = $props();

  const options = [
    { id: 'light', label: 'Light', icon: Sun },
    { id: 'system', label: 'System', icon: Monitor },
    { id: 'dark', label: 'Dark', icon: Moon }
  ] as const;
</script>

<div class="theme-switch" role="radiogroup" aria-label="Theme">
  {#each options as option (option.id)}
    <button
      type="button"
      role="radio"
      aria-checked={value === option.id}
      aria-label={option.label}
      title={option.label}
      class={{ active: value === option.id }}
      {disabled}
      onclick={() => onchange(option.id)}
    >
      <option.icon size={16} />
    </button>
  {/each}
</div>
