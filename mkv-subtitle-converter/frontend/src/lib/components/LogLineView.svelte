<script lang="ts">
  import Check from '@lucide/svelte/icons/check';
  import CircleCheck from '@lucide/svelte/icons/circle-check';
  import CircleX from '@lucide/svelte/icons/circle-x';
  import FileText from '@lucide/svelte/icons/file-text';
  import Info from '@lucide/svelte/icons/info';
  import OctagonX from '@lucide/svelte/icons/octagon-x';
  import Package from '@lucide/svelte/icons/package';
  import Rocket from '@lucide/svelte/icons/rocket';
  import Search from '@lucide/svelte/icons/search';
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
    check: Check,
    error: CircleX,
    skip: SkipForward,
    info: Info,
    rocket: Rocket,
    package: Package,
    file: FileText,
    probe: Search,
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
