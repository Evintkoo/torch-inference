<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-01/04 #install: choose a build, then tell a running process from a loaded
     model. #download keeps resolving, and ONNX keeps a download per platform. -->
<script lang="ts">
  import { builds, checks } from "../../content/home";
  import { downloads } from "../../content/landing";
  import { links } from "../../content/site";
  import { linkAttrs } from "@torviello/design/src/lib/link";
  import { copyText } from "../../features/copy-command/copy-command";
  import SectionHead from "@torviello/design/src/ui/SectionHead.svelte";
  import ViewTabs from "@torviello/design/src/ui/ViewTabs.svelte";

  let build = $state<string>(builds[0].id);
  let check = $state<string>(checks[0].id);
  let copied = $state(false);

  async function copy(): Promise<void> {
    const command = checks.find((c) => c.id === check)!.command;
    copied = await copyText(command, navigator.clipboard);
    if (copied) setTimeout(() => (copied = false), 2000);
  }
</script>

<span id="download"></span>
<section class="tv-band tv-install" id="install">
  <div class="tv-wrap tv-split">
    <div class="tv-underline">
      <SectionHead eyebrow="First run" lines={["Choose your build"]} />
      <ViewTabs views={builds} active={build} label="Build" onselect={(id) => (build = id)} />
      {#each builds as item (item.id)}
        <div id="view-panel-{item.id}" role="tabpanel" aria-labelledby="view-tab-{item.id}" hidden={item.id !== build}>
          <p class="tv-install__body">{item.body}</p>
          {#if item.id === "onnx"}
            <p class="tv-install__downloads">
              {#each downloads as download (download.href)}
                <a class="tv-text-link" href={download.href}>{download.label}</a>
              {/each}
              <a class="tv-text-link" href={links.releases} {...linkAttrs(true)}>Checksums</a>
            </p>
            <a class="tv-text-link" href={links.install}>Open installation guide</a>
          {:else}
            <a class="tv-text-link" href="{links.repo}/blob/main/torviello-engine/README.md" {...linkAttrs(true)}>View source build instructions</a>
          {/if}
        </div>
      {/each}
    </div>
    <div class="tv-panel tv-underline">
      <p class="tv-install__label">After startup / example checks</p>
      <ViewTabs views={checks} active={check} label="Check" onselect={(id) => (check = id)} />
      {#each checks as item (item.id)}
        <div class="tv-install__check" id="view-panel-{item.id}" role="tabpanel" aria-labelledby="view-tab-{item.id}" hidden={item.id !== check}>
          <code>{item.command}</code>
          <p class="tv-install__status">{item.status}</p>
          <p class="tv-install__body">{item.body}</p>
        </div>
      {/each}
      <button type="button" class="tv-install__copy" aria-label="Copy check command" onclick={copy}>
        {copied ? "Copied" : "Copy command"}
      </button>
    </div>
  </div>
</section>

<style>
  .tv-install__body {
    color: var(--tv-text-muted);
  }

  .tv-install__downloads {
    display: flex;
    flex-wrap: wrap;
    gap: var(--tv-space-6);
    margin: 0;
  }

  .tv-install__label {
    margin: 0 0 var(--tv-space-4);
    color: var(--tv-text-muted);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-xs);
    text-transform: uppercase;
  }

  .tv-install__check {
    min-height: 13rem;
    padding-top: var(--tv-space-4);
  }

  .tv-install__check code {
    color: var(--tv-action-primary);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-sm);
    overflow-wrap: anywhere;
  }

  .tv-install__status {
    margin: var(--tv-space-4) 0 0;
    font-size: var(--tv-size-xl);
    font-weight: var(--tv-weight-medium);
  }

  .tv-install__copy {
    min-height: 44px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--tv-action-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-ui);
    cursor: pointer;
  }
</style>
