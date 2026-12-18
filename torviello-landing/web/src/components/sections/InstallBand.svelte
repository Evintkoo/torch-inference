<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-06 terminal band — explanatory copy beside the illustrative pip/serve
     example, which keeps its visible ILLUSTRATIVE label. -->
<script lang="ts">
  import type { InstallBandContent } from "../../content/types";
  import Button from "../ui/Button.svelte";
  import TerminalCard from "../ui/TerminalCard.svelte";

  let { content }: { content: InstallBandContent } = $props();
</script>

<section class="tv-terminal-band" aria-labelledby="tv-install-title">
  <div class="tv-terminal-band__copy">
    <h2 class="tv-section__title" id="tv-install-title">{content.heading}</h2>
    <p class="tv-section__sub">{content.body}</p>
    <Button variant="ghost" {...content.docs} />
  </div>
  <div class="tv-terminal-band__terminal">
    <TerminalCard {...content.example} bare />
  </div>
</section>

<style>
  .tv-terminal-band {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-items: center;
    gap: var(--tv-space-8);
    padding-top: var(--tv-space-12);
    border-top: 1px solid var(--tv-border-panel-strong);
  }

  .tv-terminal-band__copy .tv-section__sub {
    margin-bottom: var(--tv-space-6);
  }

  @media (min-width: 1024px) {
    .tv-terminal-band {
      grid-template-columns: minmax(0, 5fr) minmax(0, 6fr);
      gap: var(--tv-space-16);
    }
  }
</style>
