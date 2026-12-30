<!-- Copyright (c) 2026 Torviello. -->
<!-- The state of one thing. Words, shape and border carry it; colour only
     reinforces. A change of the words is announced. -->
<script lang="ts">
  interface Props {
    state: "ok" | "busy" | "warn" | "bad" | "off";
    /** The state in words. */
    label: string;
    /** Without the border, for a row or a rail. */
    bare?: boolean;
  }

  let { state, label, bare = false }: Props = $props();

  const shapes: Record<Props["state"], string> = {
    ok: "M2 6.5 5 9.5 10 3",
    busy: "M6 1.5a4.5 4.5 0 1 1-4.5 4.5",
    warn: "M6 1.5 11 10.5H1zM6 5v2M6 8.8v.2",
    bad: "M2.5 2.5l7 7M9.5 2.5l-7 7",
    off: "M2 6h8",
  };
</script>

<span class="tv-status tv-size-sm tv-semibold" role="status" data-state={state} data-bare={bare || undefined}>
  <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true" focusable="false"><path d={shapes[state]} /></svg>
  <span>{label}</span>
</span>

<style>
  .tv-status {
    display: inline-flex;
    align-items: center;
    gap: var(--tv-space-2);
    max-width: 100%;
    padding: var(--tv-space-1) var(--tv-space-3);
    border: 1px solid currentColor;
    border-radius: var(--tv-radius-control);
    line-height: var(--tv-leading-ui);
    overflow-wrap: anywhere;
  }

  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  [data-state="ok"] {
    color: var(--tv-accent-secondary);
  }

  [data-state="busy"] {
    color: var(--tv-text-primary);
    border-style: dotted;
  }

  [data-state="warn"] {
    color: var(--tv-accent-orange-light);
  }

  [data-state="bad"] {
    color: var(--tv-action-primary);
    border-style: double;
    border-width: 3px;
  }

  [data-state="off"] {
    color: var(--tv-text-muted);
    border-style: dashed;
  }

  .tv-status[data-bare] {
    padding: 0;
    border: 0;
    font-weight: var(--tv-weight-regular);
  }
</style>
