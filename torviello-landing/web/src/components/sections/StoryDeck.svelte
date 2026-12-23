<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17 story: the deck. Slides are ordinary sections in the page flow, so it
     reads without JS and prints one slide per page; scroll-snap is proximity
     only (never a trap). With JS: slide dots/buttons, ArrowLeft/Right,
     ArrowUp/Down, PageUp/Down, Home/End, focus moves to the slide heading and a
     polite live region names the slide. Up/Down/Page keys leave the native
     scroll alone while the current slide still has unseen content. Smooth
     scrolling only when the reader has not asked for reduced motion. -->
<script lang="ts">
  import type { Slide } from "../../content/benchmark-story";
  import type { Action } from "../../content/types";
  import DeckNav from "@torviello/design/src/ui/molecules/DeckNav.svelte";
  import StorySlide from "./StorySlide.svelte";

  interface Props {
    slides: readonly Slide[];
    meta: { label: string; date: string; host: string };
    actions: { primary: Action; secondary: Action };
    onproof: () => void;
  }

  let { slides, meta, actions, onproof }: Props = $props();

  let active = $state(0);
  const n = $derived(slides.length);

  const sectionOf = (i: number): HTMLElement | null => document.getElementById(`slide-${slides[i]?.id}`);

  function go(target: number): void {
    const i = Math.min(Math.max(target, 0), n - 1);
    active = i;
    const reduce = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
    sectionOf(i)?.scrollIntoView?.({ behavior: reduce ? "auto" : "smooth", block: "start" });
    document.getElementById(`slide-${slides[i]?.id}-title`)?.focus({ preventScroll: true });
  }

  /** True when the current slide has nothing left to scroll to in that direction. */
  function atEdge(direction: 1 | -1): boolean {
    const rect = sectionOf(active)?.getBoundingClientRect();
    if (!rect) return true;
    return direction === 1 ? rect.bottom <= window.innerHeight + 8 : rect.top >= -8;
  }

  function onkeydown(event: KeyboardEvent): void {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const target = event.target as HTMLElement | null;
    if (target && /^(INPUT|TEXTAREA|SELECT)$/.test(target.tagName)) return;
    const k = event.key;
    let next: number | null = null;
    if (k === "ArrowRight") next = active + 1;
    else if (k === "ArrowLeft") next = active - 1;
    else if (k === "Home") next = 0;
    else if (k === "End") next = n - 1;
    else if ((k === "ArrowDown" || k === "PageDown") && atEdge(1)) next = active + 1;
    else if ((k === "ArrowUp" || k === "PageUp") && atEdge(-1)) next = active - 1;
    if (next === null || next < 0 || next > n - 1 || next === active) return;
    event.preventDefault();
    go(next);
  }

  // Follow the reader: the slide crossing the middle band of the screen is current.
  $effect(() => {
    if (typeof IntersectionObserver === "undefined") return;
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!entry.isIntersecting) continue;
          const i = slides.findIndex((s) => `slide-${s.id}` === entry.target.id);
          if (i >= 0) active = i;
        }
      },
      { rootMargin: "-45% 0px -45% 0px" },
    );
    for (let i = 0; i < slides.length; i++) {
      const el = sectionOf(i);
      if (el) observer.observe(el);
    }
    return () => observer.disconnect();
  });
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (key handling for slide navigation) -->
<section class="tv-deck" aria-label="Benchmark story" {onkeydown}>
  {#each slides as slide, i (slide.id)}
    <StorySlide {slide} index={i} total={n} {onproof} {actions} />
  {/each}
  <DeckNav
    slides={slides.map((s) => ({ id: s.id, heading: s.heading }))}
    {active}
    {meta}
    onnavigate={go}
  />
</section>

<style>
  .tv-deck {
    position: relative;
  }

  /* Proximity snapping only: it never traps the reader (LP-17). */
  :global(html:has(.tv-deck)) {
    scroll-snap-type: y proximity;
    /* Height reserved for the pinned strip: two wrapped rows on phones, one row
       from 768px. Slides pad their bottom by it; scroll-padding keeps anchors
       and snaps clear of it. */
    --tv-deck-strip-h: calc(var(--tv-space-16) * 2);
    scroll-padding-bottom: calc(var(--tv-deck-strip-h) + env(safe-area-inset-bottom, 0px));
  }

  @media (min-width: 768px) {
    :global(html:has(.tv-deck)) {
      --tv-deck-strip-h: calc(var(--tv-space-16) + var(--tv-space-4));
    }
  }
</style>
