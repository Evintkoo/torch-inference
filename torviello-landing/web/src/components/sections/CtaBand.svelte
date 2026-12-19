<!-- Copyright (c) 2026 Torviello. -->
<!-- Landing redesign (ticket 0041, LP-07): the closing call-to-action band.
     The inverse button is this region's primary; the ghost keeps the safe
     external GitHub link. No photograph: heading, one sentence, two actions. -->
<script lang="ts">
  import type { CtaContent } from "../../content/types";
  import Button from "../ui/Button.svelte";

  let { content }: { content: CtaContent } = $props();
</script>

<section class="tv-cta" aria-label="Get started">
  <div class="tv-cta__copy">
    <h2 class="tv-cta__heading">{content.heading}</h2>
    <p class="tv-cta__body">{content.body}</p>
  </div>
  <div class="tv-cta__actions">
    <Button variant="inverse" {...content.primary} />
    <Button variant="ghost" {...content.secondary} />
  </div>
</section>

<style>
  .tv-cta {
    position: relative;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-8);
    padding-top: var(--tv-space-12);
    padding-bottom: var(--tv-space-8);
    border-top: 1px solid var(--tv-border-panel-strong);
  }

  .tv-cta::before {
    content: "";
    position: absolute;
    top: -1px;
    left: 0;
    width: 96px;
    height: 3px;
    background: var(--tv-action-primary);
  }

  .tv-cta__heading {
    margin: 0;
    color: var(--tv-text-primary);
    font-size: clamp(40px, 7vw, 96px);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: -0.05em;
    line-height: 0.95;
  }

  .tv-cta__body {
    margin: var(--tv-space-6) 0 0;
    max-width: 36ch;
    color: var(--tv-text-muted);
    line-height: 1.65;
  }

  .tv-cta__actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-3);
  }

  /* On midnight the inverse (midnight-filled) primary would vanish: it takes
     the action orange here, keeping the label contrast the tokens guarantee. */
  .tv-cta :global(.tv-button--inverse) {
    background: var(--tv-action-primary);
    border-color: transparent;
    color: var(--tv-action-label);
  }

  .tv-cta :global(.tv-button--inverse):hover:not([aria-disabled="true"]) {
    background: var(--tv-action-primary-hover);
  }

  @media (min-width: 900px) {
    .tv-cta {
      grid-template-columns: minmax(0, 7fr) minmax(0, 4fr);
      gap: var(--tv-space-16);
      align-items: end;
    }
  }
</style>
