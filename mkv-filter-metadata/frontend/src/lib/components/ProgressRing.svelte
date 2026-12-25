<script lang="ts">
  interface Props {
    /** Progress from 0 to 100. Values outside the range are clamped. */
    percent: number;
    /** Outer diameter in px. */
    size?: number;
    /** Accessible name announced by screen readers. */
    label?: string;
  }

  let { percent, size = 104, label = 'Overall progress' }: Props = $props();

  const STROKE = 9;
  const RADIUS = 44;
  const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

  let clamped = $derived(Math.min(100, Math.max(0, Number.isFinite(percent) ? percent : 0)));
  let offset = $derived(CIRCUMFERENCE * (1 - clamped / 100));
</script>

<div
  class="progress-ring"
  style="width: {size}px; height: {size}px;"
  role="progressbar"
  aria-label={label}
  aria-valuemin={0}
  aria-valuemax={100}
  aria-valuenow={Math.round(clamped)}
>
  <svg viewBox="0 0 100 100" aria-hidden="true">
    <defs>
      <linearGradient id="progress-ring-gradient" x1="0%" y1="0%" x2="100%" y2="100%">
        <stop offset="0%" stop-color="var(--accent-color)" />
        <stop offset="100%" stop-color="var(--accent-gradient-end)" />
      </linearGradient>
    </defs>
    <circle class="track" cx="50" cy="50" r={RADIUS} fill="none" stroke-width={STROKE} />
    <circle
      class="arc"
      cx="50"
      cy="50"
      r={RADIUS}
      fill="none"
      stroke-width={STROKE}
      stroke-linecap="round"
      stroke-dasharray={CIRCUMFERENCE}
      stroke-dashoffset={offset}
      transform="rotate(-90 50 50)"
    />
  </svg>
  <span class="ring-value">{Math.round(clamped)}%</span>
</div>

<style lang="scss">
  .progress-ring {
    position: relative;
    display: grid;
    place-items: center;
    flex-shrink: 0;
  }

  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    filter: drop-shadow(0 0 8px var(--accent-soft));
  }

  .track {
    stroke: var(--border-color);
  }

  .arc {
    stroke: url(#progress-ring-gradient);
    transition: stroke-dashoffset 0.25s ease-out;

    @media (prefers-reduced-motion: reduce) {
      transition: none;
    }
  }

  .ring-value {
    position: relative;
    font-size: 1.2rem;
    font-weight: 700;
    color: var(--text-primary);
    font-variant-numeric: tabular-nums;
  }
</style>
