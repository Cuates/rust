<script lang="ts">
  import ChartColumn from '@lucide/svelte/icons/chart-column';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import CircleX from '@lucide/svelte/icons/circle-x';
  import Info from '@lucide/svelte/icons/info';
  import OctagonX from '@lucide/svelte/icons/octagon-x';
  import SkipForward from '@lucide/svelte/icons/skip-forward';
  import TriangleExclamationPoint from '@lucide/svelte/icons/triangle-exclamation-point';
  import type { Component } from 'svelte';
  import { parseLogLine, type LogIconKey } from '../utils/logLine';

  let { line }: { line: string } = $props();

  const ICONS: Record<LogIconKey, Component> = {
    warn: TriangleExclamationPoint,
    success: CircleCheck,
    error: CircleX,
    skip: SkipForward,
    info: Info,
    abort: OctagonX,
    metrics: ChartColumn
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
    color: var(--text-secondary);
  }

  .log-icon-error,
  .log-icon-abort {
    color: var(--danger-color);
  }
  .log-icon-warn {
    color: var(--warning-color);
  }
  .log-icon-success {
    color: var(--success-color);
  }
  .log-icon-info,
  .log-icon-metrics {
    color: var(--info-color);
  }
  .log-icon-skip {
    color: var(--text-secondary);
  }
</style>
