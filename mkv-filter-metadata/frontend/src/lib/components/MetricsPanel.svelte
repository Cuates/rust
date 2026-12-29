<script lang="ts">
  import { pipeline } from '#lib/stores/pipeline.svelte.ts';
  import { formatBytes } from '../utils/formatters';
  import { UI_STRINGS } from '../constants';
  import ProgressRing from './ProgressRing.svelte';

  /** True once the user has ever started a run in this session. */
  let hasEverRun = $derived(pipeline.hasProcessClicked);

  /**
   * `storageSavedPercent` is positive when the output is smaller than the
   * original, so the displayed change is its negation: shrinking files show
   * "-12.00%" (green) and growing files show "+12.00%" (red).
   */
  function storageDeltaLabel(savedPercent: number): string {
    const delta = -savedPercent;
    if (Math.abs(delta) < 0.005) return '0.00%';
    return `${delta > 0 ? '+' : '-'}${Math.abs(delta).toFixed(2)}%`;
  }
</script>

<!--
  MetricsPanel is always mounted. It never conditionally appears/disappears,
  eliminating the layout jump that occurred on every pipeline start.
  Content inside transitions between three states:
    1. Idle (never run)    — placeholder
    2. Active              — live progress bars
    3. Last Run (summary)  — post-run summary card
-->
<div class="metrics-panel-row container-inline" aria-live="polite" aria-atomic="false">
  {#if pipeline.processingActive}
    <!-- ── Active state ── -->
    <div class="active-content">
      <div class="progress-container-block">
        <div class="ring-block">
          <ProgressRing percent={pipeline.overallProgress} />
          <div class="ring-meta">
            <span class="sub-metric-label ring-caption">{UI_STRINGS.OVERALL_PROGRESS}</span>
            <span class="sub-metric-label">
              {UI_STRINGS.TOTAL_SCANNED} <strong>{pipeline.currentFileIndex}</strong> / {pipeline.totalFilesCount}
              file(s)
            </span>
            <span class="sub-metric-label">
              {UI_STRINGS.TOTAL_SIZE}
              <strong>{formatBytes(pipeline.totalScannedBytes)}</strong>
            </span>
          </div>
        </div>
        {#each pipeline.activeTaskList as activeFile (activeFile.filename)}
          <div class="progress-bar-track intra-track">
            <div class="progress-bar-fill intra-fill" style="width: {activeFile.progress}%;"></div>
          </div>
          <div class="progress-labels-sub-row intra-row">
            <span class="sub-metric-label intra-label" title={activeFile.filename}>
              {UI_STRINGS.PROCESSING} <strong>{activeFile.filename}</strong>
            </span>
            <span class="sub-metric-label text-right intra-value">
              <strong>{activeFile.progress.toFixed(1)}%</strong>
            </span>
          </div>
        {/each}
      </div>
      <div class="time-container-block">
        <span class="total-time-title">{UI_STRINGS.TOTAL_CONVERSION_TIME}</span>
        <span class="total-time-value">{pipeline.runningTimeFormatted}</span>
        <span class="total-time-title">{UI_STRINGS.ETA}</span>
        <span class="total-time-value">{pipeline.etaFormatted}</span>
      </div>
    </div>
  {:else if hasEverRun && pipeline.lastRunSummary}
    <!-- ── Last Run summary card ── -->
    <div class="last-run-content">
      <p class="last-run-title">{UI_STRINGS.LAST_RUN}</p>
      <div class="last-run-grid">
        <div class="last-run-stat">
          <span class="stat-label">{UI_STRINGS.FILES_PROCESSED}</span>
          <span class="stat-value">{pipeline.lastRunSummary.filesProcessed}</span>
        </div>
        <div class="last-run-stat">
          <span class="stat-label">{UI_STRINGS.DURATION}</span>
          <span class="stat-value">{pipeline.lastRunSummary.timeFormatted}</span>
        </div>
        {#if pipeline.lastRunSummary.originalBytes > 0}
          <div class="last-run-stat">
            <span class="stat-label">{UI_STRINGS.STORAGE_DELTA}</span>
            <span
              class="stat-value"
              style="color: {pipeline.lastRunSummary.storageSavedPercent >= 0.01
                ? 'var(--success-color)'
                : pipeline.lastRunSummary.storageSavedPercent <= -0.01
                  ? 'var(--danger-color)'
                  : 'var(--text-primary)'};"
            >
              {storageDeltaLabel(pipeline.lastRunSummary.storageSavedPercent)} ({formatBytes(
                pipeline.lastRunSummary.originalBytes
              )} →
              {formatBytes(pipeline.lastRunSummary.outputBytes)})
            </span>
          </div>
        {/if}
      </div>
    </div>
  {:else}
    <!-- ── Idle placeholder (never run this session) ── -->
    <div class="idle-content">
      <span class="idle-text">{UI_STRINGS.IDLE_READY}</span>
    </div>
  {/if}
</div>

<style lang="scss">
  .metrics-panel-row {
    display: flex;
    flex-direction: column;
    gap: 0.35rem;
    background-color: var(--bg-surface);
    border: 1px solid var(--border-color);
    border-radius: 16px;
    padding: 0.9rem 1.25rem;
    box-shadow: var(--shadow-card);
    flex-shrink: 0;
    min-height: 52px; /* reserve space so no layout jump */
  }

  /* ── Idle ── */
  .idle-content {
    display: flex;
    align-items: center;
    justify-content: center;
    flex: 1;
  }

  .idle-text {
    font-size: 0.82rem;
    color: var(--text-secondary);
    font-style: italic;
  }

  /* ── Last Run ── */
  .last-run-title {
    margin: 0 0 0.35rem;
    font-size: 0.78rem;
    font-weight: 700;
    color: var(--text-secondary);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .last-run-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1.5rem;
  }

  .last-run-stat {
    display: flex;
    flex-direction: column;
    gap: 0.1rem;
  }

  .stat-label {
    font-size: 0.75rem;
    color: var(--text-secondary);
  }

  .stat-value {
    font-size: 0.88rem;
    font-weight: 700;
    color: var(--text-primary);
    font-variant-numeric: tabular-nums;
  }

  /* ── Active ── */
  .progress-container-block {
    display: flex;
    flex-direction: column;
    gap: 0.25rem;
    margin-bottom: 0.5rem;
  }
  .ring-block {
    display: flex;
    align-items: center;
    gap: 1.25rem;
    padding-bottom: 0.4rem;
  }
  .ring-meta {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    min-width: 0;
  }
  .ring-caption {
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    font-size: 0.72rem;
  }
  .progress-bar-track {
    background-color: var(--border-color);
    height: 8px;
    border-radius: 99px;
    overflow: hidden;
  }
  .progress-bar-fill {
    background: linear-gradient(90deg, var(--accent-color) 0%, var(--accent-gradient-end) 100%);
    height: 100%;
    transition: width 0.2s ease-out;
  }
  .progress-labels-sub-row {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .sub-metric-label {
    font-size: 0.8rem;
    color: var(--text-secondary);

    strong {
      color: var(--text-primary);
    }
  }

  .time-container-block {
    display: flex;
    align-items: baseline;
    gap: 0.4rem;
    flex-wrap: wrap;
    border-top: 1px solid var(--border-color);
    padding-top: 0.5rem;
    font-size: 0.8rem;
  }
  .total-time-title {
    color: var(--text-secondary);
    font-weight: 500;
    white-space: nowrap;
  }
  .total-time-value {
    color: var(--metrics-time-color);
    font-weight: 700;
    font-family: monospace, system-ui;
    font-variant-numeric: tabular-nums;
    min-width: 6.5rem;
    display: inline-block;
  }

  .intra-track {
    margin-top: 4px;
    height: 4px;
  }
  .intra-fill {
    background-color: var(--metrics-time-color);
  }
  .intra-row {
    gap: 1rem;
  }
  .intra-label {
    font-size: 0.75rem;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    max-width: 80%;
  }
  .intra-value {
    font-size: 0.75rem;
    flex-shrink: 0;
  }

  .text-right {
    text-align: right;
  }

  /* Static spacing and text rules that used to be inline styles (the CSP blocks inline styles). */
  .container-inline {
    container-type: inline-size;
  }
</style>
