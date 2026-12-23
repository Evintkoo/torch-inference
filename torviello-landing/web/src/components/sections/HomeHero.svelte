<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-02: headline and two actions beside the exploded engine (a lazy chunk),
     then the four-column summary. -->
<script lang="ts">
  import type { Component } from "svelte";

  import { facts, heroCopy } from "../../content/home";
  import Button from "@torviello/design/src/ui/Button.svelte";

  let Engine = $state<Component | null>(null);

  // An effect, not onMount: it runs once, in the browser only. A failed load
  // leaves the reserved box; the copy and links work without the drawing.
  $effect(() => {
    void import("./EngineStack.svelte").then((module) => (Engine = module.default), () => {});
  });
</script>

<div>
  <div class="tv-wrap">
  <header class="tv-hero">
    <div>
      <p class="tv-eyebrow">{heroCopy.eyebrow}</p>
      <h1 class="tv-hero__title">
        {#each heroCopy.lines as line, i (line)}{#if i > 0}<br />{/if}{line}{/each}<span class="tv-hero__stop">.</span>
      </h1>
      <p class="tv-hero__body">{heroCopy.body}</p>
      <div class="tv-hero__actions">
        <Button label={heroCopy.primary.label} href={heroCopy.primary.href} />
        <a class="tv-hero__secondary" href={heroCopy.secondary.href}>{heroCopy.secondary.label}</a>
      </div>
    </div>
    <div class="tv-hero__visual">
      {#if Engine}<Engine />{/if}
    </div>
  </header>
  <dl class="tv-facts">
    {#each facts as fact (fact.label)}
      <div>
        <dt>{fact.label}</dt>
        <dd>{fact.value}</dd>
      </div>
    {/each}
  </dl>
  </div>
</div>

<style>
  .tv-hero {
    display: grid;
    grid-template-columns: 46% 54%;
    align-items: center;
    padding: var(--tv-space-8) 0 var(--tv-space-12);
  }

  .tv-hero__title {
    margin: var(--tv-space-6) 0;
    font-size: var(--tv-size-headline);
    font-weight: var(--tv-weight-medium);
    letter-spacing: var(--tv-tracking-headline);
    line-height: var(--tv-leading-display);
  }

  .tv-hero__stop {
    color: var(--tv-action-primary);
  }

  .tv-hero__body {
    max-width: 40ch;
    margin: 0;
    color: var(--tv-text-muted);
  }

  .tv-hero__actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-6);
    margin-top: var(--tv-space-8);
  }

  .tv-hero__secondary {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    color: var(--tv-text-primary);
    font-size: var(--tv-size-ui);
    text-decoration: none;
  }

  .tv-hero__secondary:hover {
    color: var(--tv-action-primary);
  }

  /* reserves the drawing's box so its arrival shifts nothing */
  .tv-hero__visual {
    min-width: 0;
    min-height: min(46vw, 640px);
  }

  .tv-facts {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: var(--tv-space-6);
    margin: 0;
    padding: var(--tv-space-6) 0;
    border-block: 1px solid var(--tv-border-glass);
  }

  .tv-facts dt {
    color: var(--tv-text-muted);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-xs);
    text-transform: uppercase;
  }

  .tv-facts dd {
    margin: var(--tv-space-1) 0 0;
    font-size: var(--tv-size-md);
    font-weight: var(--tv-weight-medium);
  }

  @media (max-width: 780px) {
    .tv-hero {
      grid-template-columns: minmax(0, 1fr);
      padding-top: var(--tv-space-12);
    }

    .tv-hero__title {
      font-size: var(--tv-size-headline-narrow);
    }

    .tv-hero__visual {
      min-height: 80vw;
      margin-top: var(--tv-space-4);
    }

    .tv-facts {
      grid-template-columns: 1fr 1fr;
    }
  }
</style>
