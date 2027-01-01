<script lang="ts">
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import CircleX from '@lucide/svelte/icons/circle-x';
  import Info from '@lucide/svelte/icons/info';
  import OctagonX from '@lucide/svelte/icons/octagon-x';
  import SkipForward from '@lucide/svelte/icons/skip-forward';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import TriangleAlert from '@lucide/svelte/icons/triangle-alert';
  import type { Component } from 'svelte';
  import { parseLogLine, type LogIconKey } from '#lib/utils/logLine.ts';

  let { line }: { line: string } = $props();

  const ICONS: Record<LogIconKey, Component> = {
    warn: TriangleAlert,
    trash: Trash2,
    success: CircleCheck,
    error: CircleX,
    skip: SkipForward,
    info: Info,
    abort: OctagonX
  };

  const parsed = $derived(parseLogLine(line));
  const Icon = $derived(parsed.icon ? ICONS[parsed.icon] : null);
</script>

{#if Icon && parsed.icon}
  {parsed.before}<span class="log-icon log-icon-{parsed.icon}" role="img" aria-label={parsed.icon}>
    <Icon size="1.1em" strokeWidth={2.25} />
  </span>{parsed.after}
{:else}
  {line}
{/if}

<style lang="scss">
  .log-icon {
    display: inline-block;
    vertical-align: -0.18em;
    margin-right: 0.45em;
    color: inherit;
  }

  .log-icon-abort {
    color: var(--danger-color);
  }
</style>
