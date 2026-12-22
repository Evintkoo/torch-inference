<!-- Copyright (c) 2026 Torviello. -->
<!-- LP3-13 (ticket 0081): commercial licensing. Two sides of one line, then the
     three documents that decide it. No contact beyond what the repository
     publishes. -->
<script lang="ts">
  import type { LicensingContent } from "../../content/types";
  import Button from "../ui/Button.svelte";

  let { content }: { content: LicensingContent } = $props();
</script>

<section class="tv-license" id="license" aria-labelledby="tv-license-title">
  <h2 class="tv-section__title" id="tv-license-title">{content.heading}</h2>
  <p class="tv-section__sub">{content.body}</p>
  <div class="tv-license__sides">
    {#each content.sides as side (side.title)}
      <div class="tv-license__side">
        <p class="tv-license__title">{side.title}</p>
        {#each side.statements as statement (statement)}<p class="tv-license__statement">{statement}</p>{/each}
      </div>
    {/each}
  </div>
  <div class="tv-license__actions">
    {#each content.actions as action, index (action.href)}
      <Button variant={index === 0 ? "primary" : "ghost"} {...action} />
    {/each}
  </div>
</section>

<style>
  .tv-license__sides {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-8);
  }

  .tv-license__side {
    border-top: 3px solid var(--tv-border-panel-strong);
  }

  .tv-license__side + .tv-license__side {
    border-top-color: var(--tv-action-primary);
  }

  .tv-license__title {
    margin: var(--tv-space-4) 0 var(--tv-space-3);
    font-size: var(--tv-size-lg);
    font-weight: var(--tv-weight-semibold);
    letter-spacing: var(--tv-tracking-heading);
    line-height: var(--tv-leading-heading);
  }

  .tv-license__statement {
    margin: 0;
    padding: var(--tv-space-3) 0;
    border-bottom: 1px solid var(--tv-border-panel);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-ui);
  }

  .tv-license__actions {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-3);
    margin-top: var(--tv-space-8);
  }

  @media (min-width: 768px) {
    .tv-license__sides {
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: var(--tv-space-12);
    }
  }
</style>
