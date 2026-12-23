<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17 story: one slide, one idea, huge type, one hero number or picture, at
     most about 25 words of body. The heading is the slide's accessible name and
     takes focus when the reader navigates. A win, a tie and a loss use the same
     structure and the same size. -->
<script lang="ts">
  import type { Slide } from "../../content/benchmark-story";
  import type { Action } from "../../content/types";
  import Button from "@torviello/design/src/ui/Button.svelte";
  import DuelBars from "../charts/DuelBars.svelte";
  import OutcomeBadge from "@torviello/design/src/ui/OutcomeBadge.svelte";
  import RaceTrack from "../charts/RaceTrack.svelte";
  import SectionLabel from "@torviello/design/src/ui/SectionLabel.svelte";
  import StoryIcon from "@torviello/design/src/ui/StoryIcon.svelte";

  interface Props {
    slide: Slide;
    index: number;
    total: number;
    onproof: () => void;
    actions: { primary: Action; secondary: Action };
  }

  let { slide, index, total, onproof, actions }: Props = $props();
  const v = $derived(slide.visual);
</script>

<section
  class="tv-slide"
  id="slide-{slide.id}"
  data-kind={v.type}
  role="group"
  aria-roledescription="slide"
  aria-labelledby="slide-{slide.id}-title"
>
  <div class="tv-slide__copy">
    <SectionLabel label="{slide.eyebrow} · {index + 1} of {total}" accent />
    <h2 class="tv-slide__title" id="slide-{slide.id}-title" tabindex="-1">{slide.heading}</h2>
    <p class="tv-slide__body">{slide.body}</p>
  </div>

  <div class="tv-slide__visual">
    {#if v.type === "question"}
      <figure class="tv-slide__queue">
        <div class="tv-slide__queue-row">
          <span class="tv-slide__queue-label">Fastest rival server</span>
          <svg viewBox="0 0 {Math.max(v.answers, 1) * 28} 24" height="24" aria-hidden="true" focusable="false">
            <circle class="tv-slide__person" cx="12" cy="12" r="10" />
          </svg>
        </div>
        <div class="tv-slide__queue-row">
          <span class="tv-slide__queue-label">Torviello engine</span>
          <svg viewBox="0 0 {v.answers * 28} 24" height="24" aria-hidden="true" focusable="false">
            {#each Array.from({ length: v.answers }, (_, k) => k) as k (k)}
              <circle class="tv-slide__person" data-first="true" cx={12 + k * 28} cy="12" r="10" />
            {/each}
          </svg>
        </div>
        <figcaption class="tv-slide__caption">
          Each dot is one answer. In the time the fastest rival server gives one, the engine gives about {v.answers}
          (the middle result of {v.tests} tests, {v.concurrency} requests at once).
        </figcaption>
      </figure>
    {:else if v.type === "race"}
      <RaceTrack runners={v.runners} uid="story-race" />
    {:else if v.type === "rules"}
      <ul class="tv-slide__rules">
        {#each v.items as item (item.icon)}
          <li class="tv-slide__rule"><StoryIcon name={item.icon} /><span>{item.text}</span></li>
        {/each}
      </ul>
    {:else if v.type === "tally"}
      <ul class="tv-slide__tally">
        {#each v.items as item (item.outcome)}
          <li class="tv-slide__tally-item" data-outcome-item={item.outcome}>
            <OutcomeBadge outcome={item.outcome} />
            <span class="tv-slide__numeral">{item.value}</span>
            <span class="tv-slide__caption">of {v.total} {item.label}</span>
          </li>
        {/each}
      </ul>
    {:else if v.type === "duel"}
      <DuelBars
        uid="story-{slide.id}"
        engine={v.engine}
        rival={v.rival}
        multiple={v.multiple}
        outcome={v.outcome}
        context={v.context}
        takeaway={v.takeaway}
      />
    {:else if v.type === "list"}
      <ul class="tv-slide__list">
        {#each v.items as item, i (i)}
          <li class="tv-slide__list-item">
            <OutcomeBadge outcome={item.outcome} />
            <span class="tv-slide__list-title">{item.title}</span>
            <span class="tv-slide__list-text">{item.text}</span>
          </li>
        {/each}
      </ul>
    {:else if v.type === "compare"}
      <ul class="tv-slide__cmps">
        {#each v.items as item (item.label)}
          <li class="tv-slide__cmp" data-direction={item.direction}>
            <span class="tv-slide__cmp-label">{item.label}</span>
            <span class="tv-slide__cmp-figures">
              <span class="tv-slide__cmp-engine">{item.engine}</span>
              <span class="tv-slide__cmp-rival">vs {item.rival}</span>
            </span>
            <span class="tv-slide__cmp-words">{item.words}.</span>
          </li>
        {/each}
      </ul>
    {:else if v.type === "facts"}
      <ul class="tv-slide__facts">
        {#each v.items as item (item)}<li>{item}</li>{/each}
      </ul>
    {:else if v.type === "proof"}
      <div class="tv-slide__actions">
        <Button label="See the proof" icon="arrow-right" onclick={onproof} />
      </div>
    {:else if v.type === "close"}
      <div class="tv-slide__actions">
        <Button label={actions.primary.label} href={actions.primary.href} icon={actions.primary.icon} />
        <Button
          label={actions.secondary.label}
          href={actions.secondary.href}
          icon={actions.secondary.icon}
          variant="ghost"
          external={actions.secondary.external}
        />
      </div>
    {/if}
  </div>
</section>

<style>
  .tv-slide {
    box-sizing: border-box;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-content: center;
    gap: var(--tv-space-8);
    min-height: calc(100svh - var(--tv-space-16) * 2);
    /* LP-17: room for the pinned deck strip (--tv-deck-strip-h) and the device safe area,
       so the last line of every slide clears the strip. */
    padding: var(--tv-space-12) 0
      calc(var(--tv-deck-strip-h, calc(var(--tv-space-16) * 2)) + env(safe-area-inset-bottom, 0px) + var(--tv-space-4));
    scroll-snap-align: start;
    scroll-margin-top: calc(var(--tv-space-16) + var(--tv-space-4));
    scroll-margin-bottom: calc(var(--tv-deck-strip-h, calc(var(--tv-space-16) * 2)) + env(safe-area-inset-bottom, 0px));
    border-bottom: 1px solid var(--tv-border-panel);
  }

  .tv-slide__copy,
  .tv-slide__visual {
    min-width: 0;
  }

  .tv-slide__title {
    margin: 0;
    font-size: var(--tv-size-h1);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: var(--tv-tracking-display);
    line-height: var(--tv-leading-display);
    overflow-wrap: break-word;
  }

  .tv-slide__title:focus-visible {
    outline-offset: var(--tv-space-2);
  }

  .tv-slide__body {
    margin: var(--tv-space-6) 0 0;
    max-width: var(--tv-measure-narrow);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-md);
    line-height: var(--tv-leading-ui);
  }

  .tv-slide__caption {
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
  }

  /* The hook sits right under the head instead of floating mid-screen. */
  .tv-slide[data-kind="question"] {
    align-content: start;
    padding-top: var(--tv-space-8);
  }

  .tv-slide__queue {
    max-width: 640px;
    margin: 0;
    display: grid;
    gap: var(--tv-space-4);
  }

  .tv-slide__queue-row {
    display: grid;
    gap: var(--tv-space-2);
  }

  .tv-slide__queue-label {
    color: var(--tv-text-primary);
    font-size: var(--tv-size-sm);
  }

  .tv-slide__queue svg {
    display: block;
    max-width: 100%;
    height: 24px;
    width: auto;
  }

  .tv-slide__person {
    fill: color-mix(in srgb, var(--tv-text-primary) 45%, var(--tv-surface-base));
  }

  .tv-slide__person[data-first="true"] {
    fill: var(--tv-action-primary);
  }

  .tv-slide__rules,
  .tv-slide__list,
  .tv-slide__cmps,
  .tv-slide__facts,
  .tv-slide__tally {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tv-slide__rules,
  .tv-slide__list,
  .tv-slide__cmps {
    display: grid;
    gap: var(--tv-space-4);
  }

  .tv-slide__rule {
    display: flex;
    align-items: center;
    gap: var(--tv-space-4);
    padding: var(--tv-space-4) var(--tv-space-6);
    border: 1px solid var(--tv-border-panel-strong);
    border-radius: var(--tv-radius-card);
    background: var(--tv-surface-card);
    font-size: var(--tv-size-md);
    line-height: 1.35;
  }

  .tv-slide__rule :global(.tv-story-icon) {
    color: var(--tv-accent-secondary);
  }

  .tv-slide__tally {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(150px, 1fr));
    gap: var(--tv-space-4);
  }

  .tv-slide__tally-item,
  .tv-slide__cmp,
  .tv-slide__list-item {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: var(--tv-space-2);
    padding: var(--tv-space-6);
    border: 1px solid var(--tv-border-panel-strong);
    border-radius: var(--tv-radius-card);
    background: var(--tv-surface-card);
  }

  .tv-slide__numeral {
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-hero);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.05em;
    line-height: 1;
  }

  .tv-slide__list-title {
    font-size: var(--tv-size-md);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-slide__list-text,
  .tv-slide__cmp-words {
    color: var(--tv-text-muted);
    line-height: 1.5;
  }

  .tv-slide__cmp-label {
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
  }

  .tv-slide__cmp-figures {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: var(--tv-space-1) var(--tv-space-4);
  }

  .tv-slide__cmp-engine {
    color: var(--tv-action-primary);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-h1);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.04em;
    line-height: 1.05;
  }

  .tv-slide__cmp-rival {
    color: var(--tv-text-muted);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-md);
  }

  .tv-slide__facts {
    display: grid;
    gap: var(--tv-space-3);
    font-size: var(--tv-size-base);
    line-height: 1.5;
  }

  .tv-slide__facts li {
    padding-left: var(--tv-space-4);
    border-left: 3px solid var(--tv-action-primary);
  }

  .tv-slide__actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-4);
  }

  @media (min-width: 1024px) {
    .tv-slide {
      grid-template-columns: minmax(0, 6fr) minmax(0, 5fr);
      align-items: center;
      gap: var(--tv-space-16);
    }
  }

  @media print {
    .tv-slide {
      min-height: 0;
      break-after: page;
      break-inside: avoid;
    }
  }
</style>
