<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-02: headline and two actions beside the exploded engine (a lazy chunk),
     then the four-column summary. -->
<script lang="ts">
  import Heading from "@torviello/design/src/typography/Heading.svelte";
  import type { Component } from "svelte";

  import { facts, heroCopy } from "../../content/home";
  import { serveCopy } from "../../content/serve";
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";

  /** Whether the newest release holds Torviello Serve (TD-10). */
  let { serve = false }: { serve?: boolean } = $props();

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
      <Heading variant="display" lines={heroCopy.lines} />
      <p class="tv-hero__body tv-type-muted">{heroCopy.body}</p>
      {#snippet actions(action: { label: string; href: string })}
        <Button label={action.label} href={action.href} />
        <a class="tv-hero__secondary" href={heroCopy.secondary.href}>{heroCopy.secondary.label}</a>
      {/snippet}
      {#if serve}
        <!-- The longer label wraps at widths where today's does not. An unseen
             copy of today's row keeps its place, so nothing else moves. -->
        <div class="tv-hero__kept">
          <div class="tv-hero__actions tv-hero__actions--over">{@render actions(serveCopy.action)}</div>
          <div class="tv-hero__actions tv-hero__actions--unseen" aria-hidden="true" inert>{@render actions(heroCopy.primary)}</div>
        </div>
      {:else}
        <div class="tv-hero__actions">{@render actions(heroCopy.primary)}</div>
      {/if}
    </div>
    <div class="tv-hero__visual">
      {#if Engine}<Engine />{/if}
    </div>
  </header>
  <dl class="tv-facts">
    {#each facts as fact (fact.label)}
      <div>
        <dt class="tv-type-meta">{fact.label}</dt>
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

  .tv-hero__body {
    max-width: 40ch;
    margin: 0;
  }

  .tv-hero__actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-6);
    margin-top: var(--tv-space-8);
  }

  .tv-hero__kept {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
  }

  .tv-hero__kept > div {
    grid-area: 1 / 1;
  }

  /* no height of its own: a second line runs on into the room below */
  .tv-hero__actions--over {
    position: relative;
    z-index: 1;
    align-self: start;
    align-content: flex-start;
    height: 0;
  }

  .tv-hero__actions--unseen {
    visibility: hidden;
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

    .tv-hero__visual {
      min-height: 80vw;
      margin-top: var(--tv-space-4);
    }

    .tv-facts {
      grid-template-columns: 1fr 1fr;
    }
  }
</style>
