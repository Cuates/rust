<script lang="ts">
  import type { CollisionPolicy, ConversionMode } from '#lib/types/ipc.ts';
  import { UI_STRINGS } from '#lib/constants.ts';

  interface Props {
    mode: ConversionMode;
    collision: CollisionPolicy;
    deleteSource: boolean;
    recursive: boolean;
    disabled?: boolean;
    mkvCount?: number;
    srtCount?: number;
  }

  let {
    mode = $bindable(),
    collision = $bindable(),
    deleteSource = $bindable(),
    recursive = $bindable(),
    disabled = false,
    mkvCount = 0,
    srtCount = 0
  }: Props = $props();

  const MODES: ConversionMode[] = ['embedded', 'loose', 'both'];
  const POLICIES: CollisionPolicy[] = ['skip', 'overwrite', 'keepBoth'];

  const countFor = (m: ConversionMode): string => {
    if (m === 'embedded') return `${mkvCount} MKV`;
    if (m === 'loose') return `${srtCount} SRT`;
    return `${mkvCount + srtCount} files`;
  };

  const deleteApplies = $derived(mode !== 'embedded');
</script>

<section class="conversion-panel card" aria-labelledby="conversion-heading">
  <div class="card-header">
    <h2 id="conversion-heading" class="card-title">Conversion</h2>
    <span class="style-chip" title="Subtitles are written with the same ASS style as before">
      Style: {UI_STRINGS.styleChip}
    </span>
  </div>

  <fieldset class="group" {disabled}>
    <legend class="group-label">Subtitle source</legend>
    <div class="mode-cards">
      {#each MODES as m (m)}
        <label class={['mode-card', { selected: mode === m }]} data-testid={`mode-${m}`}>
          <input type="radio" name="conversion-mode" value={m} bind:group={mode} />
          <span class="mode-name">{UI_STRINGS.mode[m].label}</span>
          <span class="mode-count" aria-label={`${countFor(m)} found`}>{countFor(m)}</span>
          <span class="mode-desc">{UI_STRINGS.mode[m].description}</span>
        </label>
      {/each}
    </div>
  </fieldset>

  <label class="switch-row">
    <input type="checkbox" role="switch" bind:checked={recursive} {disabled} />
    <span class="switch-text">
      <span class="switch-title">Include subfolders</span>
      <span class="switch-desc">Applies to MKV and SRT files</span>
    </span>
  </label>

  <fieldset class="group" {disabled}>
    <legend class="group-label">If the .ass file already exists</legend>
    <div class="segments">
      {#each POLICIES as p (p)}
        <label
          class={['segment', { selected: collision === p }]}
          title={UI_STRINGS.collision[p].description}
        >
          <input type="radio" name="collision-policy" value={p} bind:group={collision} />
          {UI_STRINGS.collision[p].label}
        </label>
      {/each}
    </div>
    <p class="hint">{UI_STRINGS.collision[collision].description}</p>
  </fieldset>

  <label class={['switch-row', { muted: !deleteApplies }]}>
    <input
      type="checkbox"
      role="switch"
      bind:checked={deleteSource}
      disabled={disabled || !deleteApplies}
      data-testid="delete-source"
    />
    <span class="switch-text">
      <span class="switch-title">{UI_STRINGS.deleteSource.label}</span>
      <span class="switch-desc">
        {deleteApplies ? UI_STRINGS.deleteSource.description : 'Only applies to loose .srt files.'}
      </span>
    </span>
  </label>
</section>

<style lang="scss">
  .card {
    background: var(--bg-panel);
    border: 1px solid var(--border-color);
    border-radius: var(--card-radius, 14px);
    box-shadow: var(--card-shadow, none);
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }

  .card-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    flex-wrap: wrap;
  }

  .card-title {
    margin: 0;
    font-size: 0.95rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .style-chip {
    font-size: 0.7rem;
    color: var(--text-secondary);
    background: var(--bg-surface);
    border: 1px solid var(--border-color);
    border-radius: 999px;
    padding: 3px 10px;
    white-space: nowrap;
  }

  .group {
    border: 0;
    margin: 0;
    padding: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;

    &:disabled {
      opacity: 0.55;
    }
  }

  .group-label {
    padding: 0;
    font-size: 0.72rem;
    font-weight: 500;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-secondary);
    margin-bottom: 8px;
  }

  .mode-cards {
    display: grid;
    grid-template-columns: 1fr;
    gap: 8px;
  }

  @media (max-width: 799px) {
    .mode-cards {
      grid-template-columns: repeat(3, 1fr);
    }
  }

  .mode-card {
    position: relative;
    display: grid;
    grid-template-columns: 1fr auto;
    column-gap: 8px;
    row-gap: 2px;
    padding: 10px 12px;
    background: var(--bg-surface);
    border: 1px solid var(--border-color);
    border-radius: 10px;
    cursor: pointer;
    transition:
      border-color 0.15s,
      background 0.15s;

    &:hover {
      border-color: var(--accent-color);
    }

    &.selected {
      border-color: var(--accent-color);
      background: color-mix(in srgb, var(--accent-color) 10%, var(--bg-surface));
    }

    &:has(input:focus-visible) {
      outline: 2px solid var(--accent-color);
      outline-offset: 2px;
    }

    input {
      position: absolute;
      opacity: 0;
      inset: 0;
      margin: 0;
      cursor: inherit;
    }
  }

  .mode-name {
    font-weight: 600;
    font-size: 0.88rem;
    color: var(--text-primary);
  }

  .mode-count {
    font-size: 0.75rem;
    font-weight: 600;
    color: var(--accent-color);
    font-variant-numeric: tabular-nums;
  }

  .mode-desc {
    grid-column: 1 / -1;
    font-size: 0.74rem;
    color: var(--text-secondary);
  }

  .segments {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    border: 1px solid var(--border-color);
    border-radius: 10px;
    overflow: hidden;
    background: var(--bg-surface);
  }

  .segment {
    position: relative;
    text-align: center;
    padding: 7px 4px;
    font-size: 0.8rem;
    font-weight: 500;
    color: var(--text-secondary);
    cursor: pointer;
    transition:
      background 0.15s,
      color 0.15s;

    & + & {
      border-left: 1px solid var(--border-color);
    }

    input {
      position: absolute;
      opacity: 0;
      inset: 0;
      margin: 0;
      cursor: inherit;
    }

    &:hover {
      color: var(--text-primary);
    }

    &.selected {
      background: var(--accent-color);
      color: #fff;
    }

    &:has(input:focus-visible) {
      outline: 2px solid var(--accent-color);
      outline-offset: -2px;
    }
  }

  .hint {
    margin: 0;
    font-size: 0.74rem;
    color: var(--text-secondary);
  }

  .switch-row {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    cursor: pointer;

    &.muted {
      opacity: 0.55;
      cursor: not-allowed;
    }

    input {
      appearance: none;
      flex-shrink: 0;
      width: 34px;
      height: 20px;
      border-radius: 999px;
      background: var(--border-color);
      position: relative;
      margin: 2px 0 0;
      cursor: inherit;
      transition: background 0.15s;

      &::after {
        content: '';
        position: absolute;
        top: 2px;
        left: 2px;
        width: 16px;
        height: 16px;
        border-radius: 50%;
        background: #fff;
        transition: transform 0.15s;
      }

      &:checked {
        background: var(--accent-color);

        &::after {
          transform: translateX(14px);
        }
      }

      &:focus-visible {
        outline: 2px solid var(--accent-color);
        outline-offset: 2px;
      }
    }
  }

  .switch-text {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .switch-title {
    font-size: 0.85rem;
    font-weight: 500;
    color: var(--text-primary);
  }

  .switch-desc {
    font-size: 0.74rem;
    color: var(--text-secondary);
  }

  @media (prefers-reduced-motion: reduce) {
    .mode-card,
    .segment,
    .switch-row input,
    .switch-row input::after {
      transition: none;
    }
  }
</style>
