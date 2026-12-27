<script lang="ts">
  interface Props {
    size?: number;
  }

  let { size = 36 }: Props = $props();
</script>

<svg
  class="brand-mark"
  width={size}
  height={size}
  viewBox="0 0 256 256"
  fill="none"
  stroke-width="14"
  stroke-linecap="round"
  stroke-linejoin="round"
  aria-hidden="true"
>
  <g class="mark-dim-path">
    <path d="M128 56V92H72V128V152H48V190" />
    <path d="M72 152H96V190" />
    <path d="M184 152H208V190" />
  </g>
  <path class="mark-lit-path" d="M128 56V92H184V152H160V190" />
  <circle class="mark-root" cx="128" cy="56" r="22" stroke="none" />
  <circle class="mark-dim" cx="72" cy="128" r="18" stroke="none" />
  <circle class="mark-lit" cx="184" cy="128" r="18" stroke="none" />
  <rect class="mark-dim" x="31" y="184" width="34" height="38" rx="8" stroke="none" />
  <rect class="mark-dim" x="79" y="184" width="34" height="38" rx="8" stroke="none" />
  <rect class="mark-dim" x="191" y="184" width="34" height="38" rx="8" stroke="none" />
  <rect class="mark-leaf" x="143" y="184" width="34" height="38" rx="8" stroke="none" />
</svg>

<style lang="scss">
  .brand-mark {
    display: block;
  }

  .mark-dim-path {
    stroke: var(--mark-dim);
  }

  .mark-lit-path {
    stroke: var(--mark-lit);
  }

  .mark-root {
    fill: var(--mark-root);
  }

  .mark-dim {
    fill: var(--mark-dim);
  }

  .mark-lit {
    fill: var(--mark-lit);
  }

  .mark-leaf {
    fill: var(--mark-leaf);
  }
</style>
