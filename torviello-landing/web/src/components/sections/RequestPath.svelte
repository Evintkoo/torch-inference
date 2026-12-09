<!-- Copyright (c) 2026 Torviello. -->
<!-- Ticket 0052: the request path, the page's one idea. Four stages from the
     engine contract; a decorative signal dot travels the line (motion only
     under no-preference). Facts are contract/README text, not a transcript,
     and the caption says so. Ticket 0071 (LP-18): `attached` joins the path
     to the image above it, so the stage nodes sit on the image's lower edge
     and the caption follows the stages. -->
<script lang="ts">
  import type { PathStage } from "../../content/types";

  interface Props {
    stages: readonly PathStage[];
    /** Join the path to the visual directly above it. */
    attached?: boolean;
  }

  let { stages, attached = false }: Props = $props();
</script>

<figure class="tv-path" class:tv-path--attached={attached}>
  <div class="tv-path__track">
    <span class="tv-path__signal" aria-hidden="true"></span>
    <ol class="tv-path__stages" aria-label="Request, admission, model, result">
      {#each stages as stage (stage.name)}
        <li class="tv-path__stage">
          <span class="tv-path__node" aria-hidden="true"></span>
          <p class="tv-path__name">{stage.name}</p>
          <p class="tv-path__fact">{stage.fact}</p>
          <code class="tv-path__evidence">{stage.evidence}</code>
        </li>
      {/each}
    </ol>
  </div>
  <figcaption class="tv-path__caption">
    The path of a request, as the engine contract specifies it
  </figcaption>
</figure>

<style>
  .tv-path {
    margin: clamp(48px, 6vw, 96px) 0 0;
  }

  .tv-path--attached {
    margin-top: var(--tv-space-8);
  }

  .tv-path__caption {
    margin: var(--tv-space-8) 0 0;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
  }

  .tv-path__track {
    position: relative;
  }

  .tv-path__stages {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-8);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  /* the line itself: vertical on phones */
  .tv-path__stages::before {
    content: "";
    position: absolute;
    top: 6px;
    bottom: 6px;
    left: 5px;
    width: 1px;
    background: linear-gradient(
      to bottom,
      var(--tv-action-primary),
      var(--tv-border-panel-strong) 85%
    );
  }

  .tv-path__stage {
    position: relative;
    padding-left: var(--tv-space-8);
  }

  .tv-path__node {
    position: absolute;
    top: 0;
    left: 0;
    box-sizing: border-box;
    width: 11px;
    height: 11px;
    border: 1px solid var(--tv-action-primary);
    border-radius: 50%;
    background: var(--tv-surface-base);
  }

  .tv-path__stage:first-child .tv-path__node {
    background: var(--tv-action-primary);
  }

  .tv-path__name {
    margin: 0 0 var(--tv-space-2);
    color: var(--tv-text-primary);
    font-size: clamp(22px, 2.2vw, 28px);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.025em;
    line-height: 1.1;
  }

  .tv-path__fact {
    margin: 0 0 var(--tv-space-3);
    max-width: 34ch;
    color: var(--tv-text-muted);
    font-size: 15px;
    line-height: 1.55;
  }

  .tv-path__evidence {
    display: inline-block;
    max-width: 100%;
    color: var(--tv-accent-secondary);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-label);
    overflow-wrap: anywhere;
  }

  .tv-path__signal {
    display: none;
  }

  @media (min-width: 1024px) {
    .tv-path__stages {
      grid-template-columns: repeat(4, minmax(0, 1fr));
      gap: var(--tv-space-6);
    }

    .tv-path__stages::before {
      top: 5px;
      bottom: auto;
      left: 0;
      right: 0;
      width: auto;
      height: 1px;
      background: linear-gradient(
        to right,
        var(--tv-action-primary),
        var(--tv-border-panel-strong) 90%
      );
    }

    .tv-path__stage {
      padding-left: 0;
      padding-top: var(--tv-space-8);
    }

    /* the line runs along the image's lower edge; nodes straddle it */
    .tv-path--attached {
      margin-top: -6px;
    }
  }

  @keyframes tv-signal-y {
    0% { top: 0; opacity: 0; }
    8% { opacity: 1; }
    88% { opacity: 1; }
    100% { top: calc(100% - 9px); opacity: 0; }
  }

  @keyframes tv-signal-x {
    0% { left: 0; opacity: 0; }
    6% { opacity: 1; }
    90% { opacity: 1; }
    100% { left: calc(100% - 9px); opacity: 0; }
  }

  /* The page's one non-user-triggered motion: a signal crossing the path */
  @media (prefers-reduced-motion: no-preference) {
    .tv-path__signal {
      position: absolute;
      z-index: 2;
      display: block;
      width: 9px;
      height: 9px;
      border-radius: 50%;
      background: var(--tv-action-primary);
      box-shadow: 0 0 14px 3px var(--tv-glow-orange);
      top: 0;
      left: 1px;
      animation: tv-signal-y 6s cubic-bezier(0.45, 0, 0.35, 1) infinite;
    }

  }

  @media (min-width: 1024px) and (prefers-reduced-motion: no-preference) {
    .tv-path__signal {
      top: 1px;
      left: 0;
      animation-name: tv-signal-x;
    }
  }
</style>
