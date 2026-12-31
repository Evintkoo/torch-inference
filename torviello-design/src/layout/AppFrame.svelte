<!-- Copyright (c) 2026 Torviello. -->
<!-- The frame of the local app: screens in a rail with a foot for the engine,
     one screen beside it and a strip under it. The window never scrolls as a
     whole. On a phone the screens are a bar at the bottom, five at most. -->
<script lang="ts">
  import type { Snippet } from "svelte";

  import { logoMark } from "../../brand/logo-mark";
  import { keepFocus } from "../lib/keep-focus";

  interface Screen {
    id: string;
    label: string;
    href: string;
    current: boolean;
  }

  interface Props {
    /** The app's name beside the wordmark. */
    name: string;
    screens: readonly Screen[];
    foot?: Snippet;
    notice?: Snippet;
    /** The notice is not read out by itself, because the focus is on it. */
    quietNotice?: boolean;
    strip?: Snippet;
    children?: Snippet;
  }

  let { name, screens, foot, notice, quietNotice = false, strip, children }: Props = $props();

  const GLYPHS: Record<string, string> = {
    playground: "M4 5h16v14H4zM4 15l4-4 4 4 3-3 5 5",
    models: "M12 3l8 4.5v9L12 21l-8-4.5v-9zM4 7.5l8 4.5 8-4.5M12 12v9",
    activity: "M3 12h4l3-8 4 16 3-8h4",
    logs: "M4 6h16M4 12h16M4 18h10",
    api: "M8 7l-5 5 5 5M16 7l5 5-5 5",
    settings: "M4 7h10M18 7h2M4 17h2M10 17h10M14 4v6M6 14v6",
    more: "M5 12h.01M12 12h.01M19 12h.01",
  };

  let more = $state(false);
  // a bottom bar holds five: with more screens, four and "More"
  const kept = $derived(screens.length > 5 ? 4 : screens.length);
  const inMore = $derived(screens.slice(kept).some((s) => s.current));

  function onkeydown(event: KeyboardEvent): void {
    if (event.key === "Escape") more = false;
  }
</script>

<svelte:window {onkeydown} />

{#snippet link(screen: Screen, extra: boolean)}
  <a class="tv-app__link" href={screen.href} aria-current={screen.current ? "page" : undefined} data-extra={extra || undefined} onclick={() => (more = false)}>
    <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true" focusable="false"><path d={GLYPHS[screen.id]} /></svg>
    {screen.label}
  </a>
{/snippet}

<div class="tv-app" use:keepFocus tabindex="-1" data-region>
  <aside class="tv-app__rail">
    <div class="tv-app__brand">
      <span class="tv-app__mark" aria-hidden="true">{@html logoMark}</span>
      <span class="tv-semibold">torviello</span> <span class="tv-type-muted">{name}</span>
    </div>
    <nav class="tv-app__nav" aria-label="Screens">
      {#each screens.slice(0, kept) as screen (screen.id)}{@render link(screen, false)}{/each}
      {#if kept < screens.length}
        <button type="button" class="tv-app__link tv-app__more" aria-expanded={more} data-current={inMore || undefined} onclick={() => (more = !more)}>
          <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true" focusable="false"><path d={GLYPHS.more} /></svg>
          More
        </button>
        <div class="tv-app__extra" data-open={more}>
          {#each screens.slice(kept) as screen (screen.id)}{@render link(screen, true)}{/each}
        </div>
      {/if}
    </nav>
    {#if foot}<div class="tv-app__foot">{@render foot()}</div>{/if}
  </aside>
  <main class="tv-app__main" tabindex="-1" data-region>
    {#if notice}<div class="tv-app__notice" role={quietNotice ? undefined : "status"} tabindex="-1" data-region>{@render notice()}</div>{/if}
    <div class="tv-app__screens">{@render children?.()}</div>
  </main>
  {#if strip}<footer class="tv-app__strip">{@render strip()}</footer>{/if}
</div>

<style>
  .tv-app {
    display: grid;
    grid-template-columns: 212px minmax(0, 1fr);
    grid-template-rows: minmax(0, 1fr) auto;
    height: 100dvh;
    overflow: hidden;
    font-size: var(--tv-size-sm);
    line-height: var(--tv-leading-ui);
    font-variant-numeric: tabular-nums;
    color-scheme: dark;
  }

  .tv-app__rail {
    display: flex;
    flex-direction: column;
    grid-row: 1 / 3;
    min-height: 0;
    overflow-y: auto;
    padding: var(--tv-space-3) var(--tv-space-2);
    background: var(--tv-surface-card);
  }

  .tv-app__brand {
    display: flex;
    align-items: center;
    gap: var(--tv-space-2);
    padding: var(--tv-space-1) var(--tv-space-2) var(--tv-space-4);
    font-size: var(--tv-size-ui);
  }

  .tv-app__mark {
    display: inline-flex;
    width: 26px;
    height: 26px;
  }

  .tv-app__mark :global(svg) {
    width: 100%;
    height: 100%;
  }

  .tv-app__nav {
    display: grid;
    gap: var(--tv-space-1);
  }

  .tv-app__link {
    position: relative;
    display: flex;
    align-items: center;
    gap: var(--tv-space-3);
    min-height: 40px;
    padding: 0 var(--tv-space-3);
    border: 0;
    border-radius: var(--tv-radius-control);
    background: none;
    color: var(--tv-text-muted);
    font: inherit;
    text-decoration: none;
    cursor: pointer;
  }

  .tv-app__link:hover {
    color: var(--tv-text-primary);
    background: var(--tv-surface-glass);
  }

  .tv-app__link[aria-current="page"] {
    background: var(--tv-surface-raised);
    color: var(--tv-text-primary);
    font-weight: var(--tv-weight-medium);
  }

  /* the current screen has a mark as well as a background */
  .tv-app__link[aria-current="page"]::before,
  .tv-app__link[data-current]::before {
    content: "";
    position: absolute;
    top: 25%;
    bottom: 25%;
    left: 0;
    width: 3px;
    background: var(--tv-action-primary);
  }

  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  .tv-app__more {
    display: none;
  }

  .tv-app__extra {
    display: contents;
  }

  .tv-app__foot {
    margin-top: auto;
    padding: var(--tv-space-3) var(--tv-space-2) var(--tv-space-1);
    border-top: 1px solid var(--tv-border-glass);
  }

  .tv-app__main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }

  .tv-app__notice {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--tv-space-3);
    padding: var(--tv-space-2) var(--tv-space-4);
    border-bottom: 1px solid var(--tv-accent-orange-light);
  }

  .tv-app__notice:not(:has(:global(*))) {
    display: none;
  }

  .tv-app__notice :global(p) {
    margin: 0;
    max-width: none;
    overflow-wrap: anywhere;
  }

  .tv-app__screens {
    flex: 1;
    min-height: 0;
  }

  .tv-app__strip {
    min-width: 0;
    background: var(--tv-surface-card);
    border-top: 1px solid var(--tv-border-glass);
  }

  @media (max-width: 820px) {
    .tv-app {
      grid-template-columns: minmax(0, 1fr);
      grid-template-rows: minmax(0, 1fr) auto auto;
    }

    .tv-app__rail {
      grid-row: 3;
      overflow: visible;
      padding: var(--tv-space-1) max(var(--tv-space-1), env(safe-area-inset-right))
        max(var(--tv-space-1), env(safe-area-inset-bottom)) max(var(--tv-space-1), env(safe-area-inset-left));
      border-top: 1px solid var(--tv-border-glass);
    }

    .tv-app__brand,
    .tv-app__foot {
      display: none;
    }

    .tv-app__nav {
      position: relative;
      display: flex;
    }

    .tv-app__link {
      flex: 1 1 0;
      flex-direction: column;
      justify-content: center;
      gap: var(--tv-space-1);
      min-width: 0;
      min-height: 52px;
      padding: var(--tv-space-1) 0;
      font-size: var(--tv-size-xs);
    }

    .tv-app__link[aria-current="page"]::before,
    .tv-app__link[data-current]::before {
      top: 0;
      bottom: auto;
      left: 30%;
      right: 30%;
      width: auto;
      height: 3px;
    }

    .tv-app__more {
      display: flex;
    }

    .tv-app__extra {
      position: absolute;
      right: 0;
      bottom: 100%;
      z-index: 6;
      display: none;
      min-width: 180px;
      padding: var(--tv-space-1);
      border: 1px solid var(--tv-text-muted);
      border-radius: var(--tv-radius-panel);
      background: var(--tv-surface-elevated);
    }

    .tv-app__extra[data-open="true"] {
      display: grid;
    }
  }
</style>
