<!-- Copyright (c) 2026 Torviello. -->
<!-- What a loaded model runs on, and why not on the Neural Engine although that
     is switched on. -->
<script lang="ts">
  import type { Model } from "./api";
  import { device } from "./format";

  /** `engineDevice` is what the engine would choose for a new model. */
  let { model, engineDevice }: { model: Model; engineDevice: string | null } = $props();

  const passed = $derived(engineDevice === "coreml" && model.runs_on === "cpu");
</script>

<dl>
  <div><dt class="tv-type-muted">Runs on</dt><dd>{device(model.runs_on!)}</dd></div>
</dl>
{#if passed}
  <p class="tv-type-muted">
    {model.task === "detection"
      ? "The Neural Engine is used only by models that name what is in a photo."
      : "The Neural Engine is on, but this model runs on the processor: its answers there differed too much, or it cannot run there."}
  </p>
{/if}

<style>
  dl,
  p {
    margin: 0;
  }

  dl div {
    display: flex;
    justify-content: space-between;
    gap: var(--tv-space-4);
  }

  dd {
    margin: 0;
    text-align: right;
  }
</style>
