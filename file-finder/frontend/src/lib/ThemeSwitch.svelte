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

  let buttons: (HTMLButtonElement | undefined)[] = [];

  // Radio-group keys: arrows move and select (wrapping), Home and End jump to the ends.
  function onkeydown(event: KeyboardEvent) {
    const current = options.findIndex((option) => option.id === value);
    let next: number;
    switch (event.key) {
      case 'ArrowRight':
      case 'ArrowDown':
        next = (current + 1) % options.length;
        break;
      case 'ArrowLeft':
      case 'ArrowUp':
        next = (current - 1 + options.length) % options.length;
        break;
      case 'Home':
        next = 0;
        break;
      case 'End':
        next = options.length - 1;
        break;
      default:
        return;
    }
    event.preventDefault();
    onchange(options[next].id);
    buttons[next]?.focus();
  }
</script>

<div class="theme-switch" role="radiogroup" aria-label="Theme">
  {#each options as option, index (option.id)}
    <button
      bind:this={buttons[index]}
      type="button"
      role="radio"
      tabindex={value === option.id ? 0 : -1}
      {onkeydown}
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
