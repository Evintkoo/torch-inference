<!-- Copyright (c) 2026 Torviello. -->
<!-- How far one long job is, as a native progress bar. The numbers in words are
     the page's to write beside it. -->
<script lang="ts">
  interface Props {
    /** Names the job for screen readers. */
    label: string;
    value: number;
    /** The whole job; null when it is not known. */
    max: number | null;
  }

  let { label, value, max }: Props = $props();
</script>

<progress class="tv-progress" aria-label={label} {...max ? { value, max } : {}}></progress>

<style>
  .tv-progress {
    appearance: none;
    display: block;
    width: 100%;
    height: var(--tv-space-2);
    overflow: hidden;
    border: 0;
    border-radius: var(--tv-radius-control);
    background: color-mix(in srgb, var(--tv-text-primary) 45%, transparent);
    color: var(--tv-action-primary);
  }

  .tv-progress::-webkit-progress-bar {
    background: color-mix(in srgb, var(--tv-text-primary) 45%, transparent);
  }

  .tv-progress::-webkit-progress-value {
    background: var(--tv-action-primary);
  }

  .tv-progress::-moz-progress-bar {
    background: var(--tv-action-primary);
  }
</style>
