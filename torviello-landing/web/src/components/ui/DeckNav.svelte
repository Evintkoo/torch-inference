<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17 story: the persistent deck strip. LOCAL-ONLY label, date and host stay
     visible; a slim progress bar, slide dots, previous/next and a visible
     "3 / 12" counter. Everything is an anchor to a slide, so it works without
     JS; with JS the handler scrolls, moves focus and stays in step. -->
<script lang="ts">
  interface Props {
    slides: readonly { id: string; heading: string }[];
    active: number;
    meta: { label: string; date: string; host: string };
    onnavigate: (index: number) => void;
  }

  let { slides, active, meta, onnavigate }: Props = $props();

  const n = $derived(slides.length);
  const progress = $derived(((active + 1) / n) * 100);
  const go = (i: number) => (event: MouseEvent) => {
    event.preventDefault();
    onnavigate(i);
  };
</script>

<div class="tv-deck-nav" role="group" aria-label="Story navigation">
  <div class="tv-deck-nav__progress" aria-hidden="true"><span style="width: {Math.round(progress * 100) / 100}%"></span></div>
  <div class="tv-deck-nav__row">
    <p class="tv-deck-nav__meta">
      <span class="tv-deck-nav__label">{meta.label}</span>
      <time datetime={meta.date}>{meta.date}</time>
      <span class="tv-deck-nav__host">{meta.host}</span>
    </p>
    <ol class="tv-deck-nav__dots">
      {#each slides as slide, i (slide.id)}
        <li>
          <a
            class="tv-deck-nav__dot"
            href="#slide-{slide.id}"
            aria-label="Go to slide {i + 1}: {slide.heading}"
            aria-current={i === active ? "step" : undefined}
            onclick={go(i)}
          ></a>
        </li>
      {/each}
    </ol>
    <div class="tv-deck-nav__buttons">
      {#if active > 0}
        <a class="tv-deck-nav__btn" href="#slide-{slides[active - 1]?.id}" onclick={go(active - 1)}>Previous</a>
      {:else}
        <span class="tv-deck-nav__btn" aria-disabled="true">Previous</span>
      {/if}
      <p class="tv-deck-nav__count">{active + 1} / {n}</p>
      {#if active < n - 1}
        <a class="tv-deck-nav__btn" href="#slide-{slides[active + 1]?.id}" onclick={go(active + 1)}>Next</a>
      {:else}
        <span class="tv-deck-nav__btn" aria-disabled="true">Next</span>
      {/if}
    </div>
  </div>
  <p class="tv-deck-nav__live" aria-live="polite">Slide {active + 1} of {n}: {slides[active]?.heading}</p>
</div>

<style>
  .tv-deck-nav {
    position: sticky;
    bottom: 0;
    z-index: 15;
    border-top: 1px solid var(--tv-border-panel-strong);
    background: var(--tv-surface-base);
  }

  .tv-deck-nav__progress {
    height: 3px;
    background: var(--tv-border-panel);
  }

  .tv-deck-nav__progress span {
    display: block;
    height: 100%;
    background: var(--tv-action-primary);
  }

  .tv-deck-nav__row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: var(--tv-space-2) var(--tv-space-4);
    padding: var(--tv-space-2) 0;
  }

  .tv-deck-nav__meta {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-1) var(--tv-space-3);
    margin: 0;
    font-size: var(--tv-size-sm);
  }

  .tv-deck-nav__label {
    padding: var(--tv-space-1) var(--tv-space-2);
    border: 1px solid var(--tv-action-primary);
    border-radius: var(--tv-radius-control);
    color: var(--tv-action-primary);
    font-family: var(--tv-font-mono);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-deck-nav__host {
    display: none;
    color: var(--tv-text-muted);
  }

  .tv-deck-nav__dots {
    display: none;
    gap: 0;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  /* 44px hit area around a 12px mark */
  .tv-deck-nav__dot {
    position: relative;
    display: block;
    width: 44px;
    height: 44px;
  }

  .tv-deck-nav__dot::before {
    content: "";
    position: absolute;
    inset: 14px;
    box-sizing: border-box;
    border: 2px solid var(--tv-text-muted);
    border-radius: 50%;
  }

  .tv-deck-nav__dot[aria-current="step"]::before {
    border-color: var(--tv-action-primary);
    background: var(--tv-action-primary);
  }

  .tv-deck-nav__buttons {
    display: flex;
    align-items: center;
    gap: var(--tv-space-3);
  }

  .tv-deck-nav__count {
    margin: 0;
    min-width: 5ch;
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-sm);
    text-align: center;
  }

  .tv-deck-nav__btn {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    padding: 0 var(--tv-space-4);
    border: 1px solid var(--tv-border-glass);
    border-radius: var(--tv-radius-control);
    color: var(--tv-text-primary);
    font-size: var(--tv-size-sm);
    font-weight: var(--tv-weight-semibold);
    text-decoration: none;
  }

  a.tv-deck-nav__btn:hover {
    background: var(--tv-surface-raised);
  }

  .tv-deck-nav__btn[aria-disabled="true"] {
    color: var(--tv-text-muted);
    border-style: dashed;
    opacity: 0.6;
  }

  .tv-deck-nav__live {
    position: absolute;
    width: 1px;
    height: 1px;
    margin: -1px;
    padding: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }

  @media (min-width: 768px) {
    .tv-deck-nav__row {
      padding: var(--tv-space-2) 0;
    }

    .tv-deck-nav__host {
      display: inline;
    }
  }

  /* 15 dots at the 44px target need 660px: they wait for a wide strip */
  @media (min-width: 1100px) {
    .tv-deck-nav__dots {
      display: flex;
    }
  }

  @media print {
    .tv-deck-nav {
      display: none;
    }
  }
</style>
