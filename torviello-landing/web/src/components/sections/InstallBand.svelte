<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-06 terminal band — explanatory copy beside the illustrative pip/serve
     example, which keeps its visible ILLUSTRATIVE label. -->
<script lang="ts">
  import type { InstallBandContent } from "../../content/types";
  import Button from "../ui/Button.svelte";
  import TerminalCard from "../ui/TerminalCard.svelte";
  import ViewTabs from "../ui/ViewTabs.svelte";

  let { content }: { content: InstallBandContent } = $props();

  // macOS first: its session is the one that was actually run.
  let chosen = $state<string | undefined>();
  const active = $derived(chosen ?? content.platforms[0]!.id);
</script>

<section class="tv-terminal-band" id="download" aria-labelledby="tv-install-title">
  <div class="tv-terminal-band__copy">
    <h2 class="tv-section__title" id="tv-install-title">{content.heading}</h2>
    <p class="tv-section__sub">{content.body}</p>
    <div class="tv-terminal-band__downloads">
      {#each content.downloads as download (download.label)}
        <Button variant="ghost" {...download} />
      {/each}
    </div>
    <p class="tv-terminal-band__verify">
      Every file is listed in a signed checksums file. <a
        class="tv-terminal-band__link"
        href={content.verify.href}
        target="_blank"
        rel="noopener noreferrer">{content.verify.label}</a
      >.
    </p>
    <Button variant="ghost" {...content.docs} />
  </div>
  <div class="tv-terminal-band__terminal">
    <ViewTabs
      views={content.platforms.map((platform) => ({ id: platform.id, label: platform.tab }))}
      {active}
      label="Platform"
      onselect={(id) => (chosen = id)}
    />
    {#each content.platforms as platform (platform.id)}
      <div
        class="tv-terminal-band__panel"
        id="view-panel-{platform.id}"
        role="tabpanel"
        aria-labelledby="view-tab-{platform.id}"
        hidden={active !== platform.id}
      >
        <TerminalCard note={platform.note} commands={platform.commands} steps={platform.steps} bare />
        <p class="tv-terminal-band__caveat">{platform.caveat}</p>
      </div>
    {/each}
  </div>
</section>

<style>
  .tv-terminal-band {
    /* The sticky nav must not cover the heading when #download is opened. */
    scroll-margin-top: 112px;
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    align-items: start;
    gap: var(--tv-space-8);
    padding-top: var(--tv-space-12);
    border-top: 1px solid var(--tv-border-panel-strong);
  }

  .tv-terminal-band__copy .tv-section__sub {
    margin-bottom: var(--tv-space-6);
  }

  .tv-terminal-band__downloads {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-3);
    margin-bottom: var(--tv-space-4);
  }

  @media (min-width: 480px) {
    .tv-terminal-band__downloads {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }

  .tv-terminal-band__verify {
    margin: 0 0 var(--tv-space-6);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
  }

  .tv-terminal-band__terminal {
    min-width: 0;
  }

  .tv-terminal-band__panel {
    margin-top: var(--tv-space-4);
  }

  .tv-terminal-band__caveat {
    margin: var(--tv-space-4) 0 0;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
  }

  .tv-terminal-band__link {
    color: inherit;
    text-decoration: underline;
  }

  @media (min-width: 1024px) {
    .tv-terminal-band {
      grid-template-columns: minmax(0, 5fr) minmax(0, 6fr);
      gap: var(--tv-space-16);
    }
  }
</style>
