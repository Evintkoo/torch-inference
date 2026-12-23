<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-05: a local draft of a licensing inquiry. It is copied, never sent. -->
<script lang="ts">
  import { deployments, inquiry, targets } from "../../content/home";
  import { copyText } from "../../features/copy-command/copy-command";

  let use = $state<string>(deployments[0]);
  let platform = $state<string>(targets[0]);
  let copied = $state(false);
  const draft = $derived(inquiry(use, platform));

  async function copy(): Promise<void> {
    copied = await copyText(draft, navigator.clipboard);
    if (copied) setTimeout(() => (copied = false), 2000);
  }
</script>

<div class="tv-panel tv-inquiry">
  <p class="tv-inquiry__title">Prepare an inquiry</p>
  <label for="tv-inquiry-use">Deployment</label>
  <select id="tv-inquiry-use" bind:value={use}>
    {#each deployments as option (option)}<option>{option}</option>{/each}
  </select>
  <label for="tv-inquiry-platform">Target platform</label>
  <select id="tv-inquiry-platform" bind:value={platform}>
    {#each targets as option (option)}<option>{option}</option>{/each}
  </select>
  <p class="tv-inquiry__draft" aria-live="polite">{draft}</p>
  <button type="button" class="tv-inquiry__copy" onclick={copy}>{copied ? "Copied" : "Copy inquiry"}</button>
  <p class="tv-inquiry__note">Local draft only · nothing is sent</p>
</div>

<style>
  .tv-inquiry__title {
    margin: 0 0 var(--tv-space-6);
    font-size: var(--tv-size-lg);
    font-weight: var(--tv-weight-medium);
  }

  .tv-inquiry label {
    display: block;
    color: var(--tv-text-muted);
    font-size: var(--tv-size-sm);
  }

  .tv-inquiry select {
    width: 100%;
    min-height: 44px;
    margin: var(--tv-space-2) 0 var(--tv-space-4);
    padding: 0 var(--tv-space-3);
    border: 1px solid var(--tv-border-glass);
    border-radius: var(--tv-radius-control);
    background: var(--tv-surface-card);
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-ui);
  }

  .tv-inquiry__draft {
    color: var(--tv-text-muted);
  }

  .tv-inquiry__copy {
    min-height: 44px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--tv-action-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-ui);
    cursor: pointer;
  }

  .tv-inquiry__note {
    margin: 0;
    color: var(--tv-text-muted);
    font-family: var(--tv-font-mono);
    font-size: var(--tv-size-xs);
    text-transform: uppercase;
  }
</style>
