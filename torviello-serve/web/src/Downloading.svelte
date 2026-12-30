<!-- Copyright (c) 2026 Torviello. -->
<!-- How far a model's download is. -->
<script lang="ts">
  import Progress from "@torviello/design/src/ui/molecules/Progress.svelte";

  import type { Model } from "./api";
  import { bytes } from "./format";

  let { model }: { model: Model } = $props();

  const done = $derived(model.downloaded_bytes ?? 0);
</script>

<div>
  <Progress label="Downloading {model.name}" value={done} max={model.size_bytes} />
  <span class="tv-type-meta tv-mono">
    {model.downloaded_bytes === null ? "Starting" : bytes(done)}{model.size_bytes === null ? "" : ` of ${bytes(model.size_bytes)}`}
  </span>
</div>
