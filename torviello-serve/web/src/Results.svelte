<!-- Copyright (c) 2026 Torviello. -->
<!-- What the model answered, how long it took, and the same call as a command. -->
<script lang="ts">
  import TextButton from "@torviello/design/src/ui/atoms/TextButton.svelte";
  import DataTable from "@torviello/design/src/ui/molecules/DataTable.svelte";
  import ShareMeter from "@torviello/design/src/ui/molecules/ShareMeter.svelte";

  import type { Detection, Model, Prediction, Task } from "./api";
  import { curlFor } from "./curl";
  import { ms, percent } from "./format";

  interface Props {
    task: Task;
    model: Model;
    answer: { ms: number; predictions: Prediction[]; detections: Detection[] };
    file: File;
    /** The sent picture's address in the page. */
    url: string;
    own: boolean;
    origin: string;
  }

  let { task, model, answer, file, url, own, origin }: Props = $props();

  const command = $derived(curlFor(task, model.id, file.name, origin));
  const took = $derived(`${ms(answer.ms)} with ${model.name}`);
  const shares = $derived(
    answer.predictions.map((p, i) => ({
      name: p.label,
      percent: Math.round(p.score * 1000) / 10,
      tone: i === 0 ? ("engine" as const) : ("rival" as const),
    })),
  );
  const found = $derived(answer.detections.map((d, i) => ({ n: i, label: d.label, confidence: percent(d.confidence) })));

  let copied = $state("");

  async function copy(): Promise<void> {
    try {
      await navigator.clipboard.writeText(command);
      copied = "Copied";
    } catch {
      copied = "Select the command and copy it.";
    }
  }
</script>

<div class="results">
  {#if task === "classification"}
    <ShareMeter title="What the model sees" limit={took} {shares} />
  {:else}
    <DataTable
      caption="Found in the photo"
      columns={[{ key: "label", label: "Object" }, { key: "confidence", label: "Confidence", numeric: true }]}
      rows={found}
      rowKey="n"
      empty="Nothing was found in this photo."
    />
    <p class="tv-type-meta">{took}</p>
  {/if}

  <div class="results__call">
    <pre class="tv-mono tv-size-sm"><code>{command}</code></pre>
    <div class="results__actions">
      <TextButton onclick={copy}>Copy as curl</TextButton>
      {#if !own}<a class="tv-text-link tv-size-sm" href={url} download={file.name}>Save the sent picture</a>{/if}
      <span class="tv-type-meta" role="status">{copied}</span>
    </div>
    <p class="tv-type-meta">Run it in the folder that holds {file.name}.</p>
  </div>
</div>

<style>
  .results {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-6);
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  pre {
    margin: 0;
    padding: var(--tv-space-4);
    border: 1px solid var(--tv-border-glass);
    border-radius: var(--tv-radius-control);
    background: var(--tv-surface-card);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }

  .results__actions {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-2) var(--tv-space-6);
  }
</style>
