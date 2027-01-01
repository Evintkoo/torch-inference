<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17: the report's view switch. A WAI-ARIA tablist (automatic activation,
     roving tabindex, arrow/Home/End keys). The panels live in the page and
     point back with aria-labelledby="view-tab-<id>". -->
<script lang="ts">
  import { nextView } from "../../lib/tab-keys";

  interface Props {
    views: readonly { id: string; label: string }[];
    active: string;
    label: string;
    onselect: (id: string) => void;
    /** Small and neutral, for a panel inside a tool. */
    quiet?: boolean;
  }

  let { views, active, label, onselect, quiet = false }: Props = $props();

  function onkeydown(event: KeyboardEvent): void {
    const next = nextView(views.map((v) => v.id), active, event.key);
    if (next === null) return;
    event.preventDefault();
    onselect(next);
    document.getElementById(`view-tab-${next}`)?.focus();
  }
</script>

<div class="tv-tabs" data-quiet={quiet || undefined} role="tablist" aria-label={label}>
  {#each views as view (view.id)}
    <button
      type="button"
      role="tab"
      class="tv-tabs__tab"
      id="view-tab-{view.id}"
      aria-selected={active === view.id}
      aria-controls="view-panel-{view.id}"
      tabindex={active === view.id ? 0 : -1}
      onclick={() => onselect(view.id)}
      {onkeydown}
    >
      {view.label}
    </button>
  {/each}
</div>

<style>
  .tv-tabs {
    display: inline-flex;
    max-width: 100%;
    padding: var(--tv-space-1);
    gap: var(--tv-space-1);
    border: 1px solid var(--tv-border-glass);
    border-radius: var(--tv-radius-glass);
    background: var(--tv-surface-glass);
  }

  .tv-tabs__tab {
    min-height: 44px;
    padding: var(--tv-space-2) var(--tv-space-4);
    border: 0;
    border-radius: var(--tv-radius-card);
    background: transparent;
    color: var(--tv-text-muted);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-base);
    font-weight: var(--tv-weight-semibold);
    cursor: pointer;
  }

  .tv-tabs__tab[aria-selected="true"] {
    background: var(--tv-action-primary);
    color: var(--tv-action-label);
  }

  .tv-tabs__tab[aria-selected="false"]:hover {
    background: var(--tv-surface-raised);
    color: var(--tv-text-primary);
  }

  .tv-tabs[data-quiet] {
    padding: 0;
    border: 0;
    background: none;
  }

  [data-quiet] .tv-tabs__tab {
    min-height: 32px;
    padding: 0 var(--tv-space-3);
    border-radius: var(--tv-radius-control);
    font-size: var(--tv-size-sm);
    font-weight: var(--tv-weight-regular);
  }

  [data-quiet] .tv-tabs__tab[aria-selected="true"] {
    background: var(--tv-surface-raised);
    box-shadow: inset 0 -2px var(--tv-action-primary);
    color: var(--tv-text-primary);
  }

  @media (max-width: 820px) {
    [data-quiet] .tv-tabs__tab {
      min-height: 44px;
    }
  }

  @media (prefers-reduced-motion: no-preference) {
    .tv-tabs__tab {
      transition: background-color 120ms ease, color 120ms ease;
    }
  }
</style>
