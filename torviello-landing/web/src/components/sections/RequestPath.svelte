<!-- Copyright (c) 2026 Torviello. -->
<!-- Ticket 0052: the request path, the page's one idea. Four stages from the
     engine contract; a decorative signal dot travels the line (motion only
     under no-preference). Facts are contract/README text, not a transcript,
     and the caption says so. Ticket 0081 (LP3-03): each stage is a button
     that chooses its part of the engine above. Ticket 0071 (LP-18):
     `attached` joins the path to the visual above it, so the stage nodes sit
     on its lower edge and the caption follows the stages. -->
<script lang="ts">
  import type { PathStage } from "../../content/types";
  import { nextView } from "../../lib/tab-keys";

  interface Props {
    stages: readonly PathStage[];
    /** Join the path to the visual directly above it. */
    attached?: boolean;
    /** The chosen stage, 0..3. */
    selected?: number;
    onselect?: (stage: number) => void;
  }

  let { stages, attached = false, selected = 0, onselect }: Props = $props();

  // Arrow, Home and End move the choice and the focus along the path.
  function onkeydown(event: KeyboardEvent): void {
    const ids = stages.map((_, index) => String(index));
    const next = nextView(ids, String(selected), event.key);
    if (next === null) return;
    event.preventDefault();
    onselect?.(Number(next));
    document.getElementById(`tv-stage-${next}`)?.focus();
  }
</script>

<figure class="tv-path" class:tv-path--attached={attached}>
  <div class="tv-path__track">
    <span class="tv-path__signal" aria-hidden="true"></span>
    <ol class="tv-path__stages" aria-label="Request, admission, model, result">
      {#each stages as stage, index (stage.name)}
        <li class="tv-path__stage">
          <span class="tv-path__node" aria-hidden="true"></span>
          <button
            type="button"
            class="tv-path__select"
            id="tv-stage-{index}"
            aria-pressed={selected === index}
            onclick={() => onselect?.(index)}
            {onkeydown}><span class="tv-path__name">{stage.name}</span></button
          >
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

  /* the line runs along the lower edge of the drawing above it */
  .tv-path--attached {
    margin-top: -6px;
  }

  .tv-path__caption {
    margin: var(--tv-space-8) 0 0;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
  }

  .tv-path__track {
    position: relative;
  }

  /* Four stages in one row at every width, so the path keeps its direction. */
  .tv-path__stages {
    position: relative;
    display: grid;
    grid-template-columns: repeat(4, minmax(0, 1fr));
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tv-path__stages::before {
    content: "";
    position: absolute;
    top: 5px;
    left: 0;
    right: 0;
    height: 1px;
    background: linear-gradient(to right, var(--tv-action-primary), var(--tv-border-panel-strong) 90%);
  }

  .tv-path__stage {
    display: flex;
    flex-direction: column;
    align-items: center;
    min-width: 0;
    padding-top: var(--tv-space-4);
  }

  .tv-path__node {
    position: absolute;
    top: 0;
    box-sizing: border-box;
    width: 11px;
    height: 11px;
    border: 1px solid var(--tv-action-primary);
    border-radius: 50%;
    background: var(--tv-surface-base);
  }

  .tv-path__stage:nth-child(1) .tv-path__node { left: calc(12.5% - 5px); }
  .tv-path__stage:nth-child(2) .tv-path__node { left: calc(37.5% - 5px); }
  .tv-path__stage:nth-child(3) .tv-path__node { left: calc(62.5% - 5px); }
  .tv-path__stage:nth-child(4) .tv-path__node { left: calc(87.5% - 5px); }

  .tv-path__stage:has([aria-pressed="true"]) .tv-path__node {
    background: var(--tv-action-primary);
  }

  .tv-path__select {
    min-width: 44px;
    min-height: 44px;
    padding: 0;
    background: transparent;
    border: 0;
    border-bottom: 2px solid transparent;
    color: var(--tv-text-muted);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-ui);
    cursor: pointer;
  }

  .tv-path__select[aria-pressed="true"] {
    border-bottom-color: var(--tv-action-primary);
    color: var(--tv-text-primary);
  }

  .tv-path__select:hover {
    color: var(--tv-text-primary);
  }

  .tv-path__name {
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.025em;
    line-height: 1.1;
  }

  .tv-path__fact,
  .tv-path__evidence {
    display: none;
  }

  .tv-path__evidence {
    max-width: 100%;
    color: var(--tv-accent-secondary);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-sm);
    overflow-wrap: anywhere;
  }

  /* Phones show the chosen stage's fact across the whole width, under the row. */
  @media (max-width: 767px) {
    .tv-path__stages {
      padding-bottom: 116px;
    }

    .tv-path__stage:has([aria-pressed="true"]) .tv-path__fact,
    .tv-path__stage:has([aria-pressed="true"]) .tv-path__evidence {
      display: block;
      position: absolute;
      left: 0;
    }

    .tv-path__stage:has([aria-pressed="true"]) .tv-path__fact {
      top: 72px;
      margin: 0;
      color: var(--tv-text-muted);
      font-size: var(--tv-size-ui);
      line-height: 1.55;
    }

    .tv-path__stage:has([aria-pressed="true"]) .tv-path__evidence {
      bottom: 0;
    }
  }

  @media (min-width: 768px) {
    .tv-path__stage {
      position: relative;
      padding-right: var(--tv-space-3);
      padding-left: var(--tv-space-3);
      text-align: center;
    }

    .tv-path__stage:nth-child(n) .tv-path__node {
      left: calc(50% - 5px);
    }

    .tv-path__fact,
    .tv-path__evidence {
      display: block;
    }

    .tv-path__fact {
      margin: var(--tv-space-2) 0 var(--tv-space-3);
      max-width: 30ch;
      color: var(--tv-text-muted);
      font-size: var(--tv-size-ui);
      line-height: 1.55;
    }
  }

  .tv-path__signal {
    display: none;
  }

  @keyframes tv-signal-x {
    0% { left: 0; opacity: 0; }
    6% { opacity: 1; }
    90% { opacity: 1; }
    100% { left: calc(100% - 9px); opacity: 0; }
  }

  /* A signal crossing the path, only where motion is welcome */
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
      top: 1px;
      left: 0;
      animation: tv-signal-x 6s cubic-bezier(0.45, 0, 0.35, 1) infinite;
    }
  }
</style>
