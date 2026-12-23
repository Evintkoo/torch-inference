<!-- Copyright (c) 2026 Torviello. -->
<!-- LP3-02, LP3-07, LP3-08 (ticket 0081): what it is. The promise and actions,
     then the exploded engine sitting directly on the request path: one part
     above each stage. The drawing is a lazy chunk in a box reserved before it
     loads, so the headline is the largest paint. -->
<script lang="ts">
  import type { Component } from "svelte";

  import type { HeroContent, PathStage } from "../../content/types";
  import Button from "../ui/Button.svelte";
  import RequestPath from "./RequestPath.svelte";

  let { content, stages }: { content: HeroContent; stages: readonly PathStage[] } = $props();

  let selected = $state(0);
  let Engine = $state<Component<{ names: readonly string[]; selected: number; onselect: (part: number) => void }>>();

  // An effect, not onMount: it runs once, in the browser only.
  $effect(() => {
    let cancelled = false;
    // A failed load leaves the reserved box; the stages below work without it.
    import("./EngineView.svelte").then(
      (module) => {
        if (!cancelled) Engine = module.default;
      },
      () => {},
    );
    return () => {
      cancelled = true;
    };
  });

  const choose = (part: number): void => {
    selected = part;
  };
</script>

<section class="tv-hero">
  <div class="tv-hero__top">
    <h1 class="tv-hero__heading">
      <span class="tv-hero__line">{content.lead}</span>
      <span class="tv-hero__line">{content.finale}<span class="tv-hero__stop">.</span></span>
    </h1>
    <div class="tv-hero__aside">
      <p class="tv-hero__body-copy">{content.body}</p>
      <div class="tv-hero__actions">
        <Button variant="primary" {...content.primary} />
        <Button variant="ghost" {...content.secondary} />
      </div>
      <ul class="tv-hero__trust">
        {#each content.trust as item (item)}<li>{item}</li>{/each}
      </ul>
    </div>
  </div>
  <div class="tv-hero__visual">
    {#if Engine}
      <Engine names={stages.map((stage) => stage.name)} {selected} onselect={choose} />
    {/if}
  </div>
  <RequestPath {stages} {selected} onselect={choose} attached />
</section>

<style>
  .tv-hero {
    padding-top: clamp(var(--tv-space-8), 3vw, var(--tv-space-12));
  }

  .tv-hero__top {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-8);
    align-items: end;
  }

  .tv-hero__heading {
    margin: 0;
    color: var(--tv-text-primary);
    font-size: var(--tv-size-hero);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: var(--tv-tracking-display);
    line-height: var(--tv-leading-display);
  }

  .tv-hero__line {
    display: block;
  }

  .tv-hero__stop {
    color: var(--tv-action-primary);
  }

  .tv-hero__aside {
    max-width: var(--tv-measure-narrow);
    padding-bottom: var(--tv-space-2);
  }

  .tv-hero__body-copy {
    margin: 0 0 var(--tv-space-6);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-base);
    line-height: var(--tv-leading-body);
  }

  .tv-hero__actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-3);
  }

  .tv-hero__trust {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-2) var(--tv-space-6);
    margin: var(--tv-space-6) 0 0;
    padding: 0;
    list-style: none;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
  }

  .tv-hero__trust li + li {
    padding-left: var(--tv-space-6);
    border-left: 1px solid var(--tv-border-panel-strong);
  }

  /* The box is reserved by its height, so the drawing shifts nothing. A tall
     box on phones runs the engine top to bottom. */
  .tv-hero__visual {
    height: 560px;
    margin-top: var(--tv-space-8);
  }

  @media (min-width: 768px) {
    .tv-hero__visual {
      height: 372px;
      margin-top: var(--tv-space-4);
    }
  }

  @media (min-width: 1024px) {
    .tv-hero__top {
      grid-template-columns: minmax(0, 1.35fr) minmax(0, 1fr);
      gap: var(--tv-space-12);
    }

    .tv-hero__visual {
      height: 384px;
      margin-top: 0;
    }
  }
</style>
