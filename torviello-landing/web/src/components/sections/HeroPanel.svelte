<!-- Copyright (c) 2026 Torviello. -->
<!-- Landing redesign, fourth round (ticket 0052, LP-02): the asymmetric hero.
     A left-aligned display promise, a right-hand column with the body copy,
     the actions and the trust list, and beneath them the request path — the
     page's one idea. Ticket 0071 (LP-18): the visual and the path are one
     unit — the path line runs along the photograph's lower edge, and the
     hero is sized so the stage names land in the first desktop viewport. -->
<script lang="ts">
  import { onMount } from "svelte";

  import type { HeroContent, PathStage } from "../../content/types";
  import { shouldRenderMark } from "../../lib/hero-motion";
  import Button from "../ui/Button.svelte";
  import Picture from "../ui/Picture.svelte";
  import RequestPath from "./RequestPath.svelte";

  let { content, stages }: { content: HeroContent; stages: readonly PathStage[] } = $props();

  let stage = $state<HTMLElement | undefined>();
  let live = $state(false);

  function webglAvailable(): boolean {
    try {
      return document.createElement("canvas").getContext("webgl2") !== null;
    } catch {
      return false;
    }
  }

  // The hero is a 3D scene (three.js, loaded on demand): a road with lanes of light
  // flowing along it. The still photograph is the poster until the scene is ready,
  // and the whole hero without WebGL, with reduced motion or data saving.
  onMount(() => {
    const connection = (navigator as Navigator & { connection?: { saveData?: boolean } }).connection;
    const allowed = shouldRenderMark({
      webgl: webglAvailable(),
      reducedMotion: window.matchMedia("(prefers-reduced-motion: reduce)").matches,
      saveData: connection?.saveData === true,
    });
    if (!allowed || !stage) return;
    const host = stage;
    let mounted: { dispose(): void } | undefined;
    let cancelled = false;
    import("../../lib/hero-scene")
      .then(({ mountHeroScene }) => mountHeroScene(host))
      .then((scene) => {
        if (cancelled) {
          scene.dispose();
          return;
        }
        mounted = scene;
        live = true;
      })
      .catch(() => {
        live = false;
      });
    return () => {
      cancelled = true;
      mounted?.dispose();
    };
  });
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
  <figure class="tv-hero__visual" class:tv-hero__visual--live={live}>
    <Picture picture={content.picture} sizes="(min-width: 1200px) 1200px, 100vw" eager />
    <div class="tv-hero__stage" bind:this={stage} aria-hidden="true"></div>
  </figure>
  <RequestPath {stages} attached />
</section>

<style>
  .tv-hero {
    padding-top: clamp(var(--tv-space-8), 4vw, var(--tv-space-16));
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

  /* LP-15: the request path made visible — a real image, sized by its
     aspect ratio so nothing shifts, fading into the canvas toward the path */
  .tv-hero__visual {
    aspect-ratio: 16 / 9;
    margin: var(--tv-space-8) 0 0;
    overflow: hidden;
    border: 1px solid var(--tv-border-panel);
    border-radius: var(--tv-radius-card);
    background: var(--tv-surface-canvas);
    position: relative;
  }

  /* The 3D scene replaces the photograph once it is ready; the photograph
     stays in the DOM as the poster and the fallback. */
  .tv-hero__visual :global(.tv-picture) {
    transition: opacity 600ms ease;
  }

  .tv-hero__visual--live :global(.tv-picture) {
    opacity: 0;
  }

  .tv-hero__visual--live {
    background:
      radial-gradient(
        ellipse 38% 34% at 47% 52%,
        color-mix(in srgb, var(--tv-action-primary) 38%, transparent),
        transparent 72%
      ),
      linear-gradient(180deg, var(--tv-surface-canvas), color-mix(in srgb, var(--tv-surface-canvas) 82%, var(--tv-action-primary)));
  }

  .tv-hero__stage {
    position: absolute;
    inset: 0;
    pointer-events: none;
  }

  .tv-hero__stage :global(.tv-hero__canvas) {
    display: block;
    width: 100%;
    height: 100%;
  }

  @media (min-width: 768px) {
    .tv-hero__visual {
      aspect-ratio: 21 / 9;
    }
  }

  @media (min-width: 1024px) {
    .tv-hero__visual {
      border-bottom: 0;
      border-radius: var(--tv-radius-card) var(--tv-radius-card) 0 0;
    }

    .tv-hero__top {
      grid-template-columns: minmax(0, 1.35fr) minmax(0, 1fr);
      gap: var(--tv-space-12);
    }
  }
</style>
