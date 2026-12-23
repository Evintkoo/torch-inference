<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-05: a local draft of a licensing inquiry. It is copied, never sent. -->
<script lang="ts">
  import SelectField from "@torviello/design/src/ui/molecules/SelectField.svelte";
  import TextButton from "@torviello/design/src/ui/atoms/TextButton.svelte";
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
  <p class="tv-inquiry__title tv-type-title-sm">Prepare an inquiry</p>
  <SelectField id="tv-inquiry-use" label="Deployment" options={deployments} bind:value={use} />
  <SelectField id="tv-inquiry-platform" label="Target platform" options={targets} bind:value={platform} />
  <p class="tv-inquiry__draft tv-type-muted" aria-live="polite">{draft}</p>
  <TextButton onclick={copy}>{copied ? "Copied" : "Copy inquiry"}</TextButton>
  <p class="tv-inquiry__note tv-type-meta">Local draft only · nothing is sent</p>
</div>

<style>
  .tv-inquiry__title {
    margin: 0 0 var(--tv-space-6);
  }

  .tv-inquiry__note {
    margin: 0;
  }
</style>
