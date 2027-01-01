<!-- Copyright (c) 2026 Torviello. -->
<!-- The answer as rows, the limit on weak results, and the call as code. -->
<script lang="ts">
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import ShareMeter from "@torviello/design/src/ui/molecules/ShareMeter.svelte";
  import Slider from "@torviello/design/src/ui/molecules/Slider.svelte";

  import type { Detection, Model, Prediction } from "./api";
  import { SAMPLE } from "./calls";
  import CodeCall from "./CodeCall.svelte";
  import RunsOn from "./RunsOn.svelte";
  import TakingLong from "./TakingLong.svelte";
  import { ms, percent } from "./format";

  interface Props {
    model: Model;
    /** Null until the model has answered about the photo on view. */
    answer: { ms: number; predictions: Prediction[] } | null;
    /** The detections at or above the limit. */
    found: readonly Detection[];
    /** How many the model gave. */
    all: number;
    limit: number;
    marked: number | null;
    onmark: (row: number | null) => void;
    /** What stands in place of an answer. */
    waiting: string;
    failed: { why: string; advice: string; again: boolean } | null;
    onretry: () => void;
    /** Set once the answer has taken long: stops waiting for it. */
    onstop?: () => void;
    /** The sent picture's name, its address, and whether it is the person's own file. */
    photo: { name: string; url: string; own: boolean } | null;
    /** The address of the sample photo, or "". */
    sample: string;
    origin: string;
    /** What the engine would choose for a new model. */
    engineDevice: string | null;
  }

  let { model, answer, found, all, limit = $bindable(), marked, onmark, waiting, failed, onretry, onstop, photo, sample, origin, engineDevice }: Props = $props();

  const detects = $derived(model.task === "detection");
  const rows = $derived(
    detects
      ? found.map((d) => ({ name: d.label, percent: Math.round(d.confidence * 100), text: percent(d.confidence), tone: "rival" as const }))
      : (answer?.predictions ?? []).map((p, i) => ({
          name: p.label, percent: Math.round(p.score * 100), text: percent(p.score), tone: i === 0 ? ("engine" as const) : ("rival" as const),
        })),
  );
  const title = $derived(!detects ? "Best matches" : `${found.length} ${found.length === 1 ? "object" : "objects"} found`);
  const unanswered = "The model gave no answer for this photo.";
  const empty = $derived(!!answer && !detects && !rows.length);
  const said = $derived(!answer ? "" : empty ? unanswered : `${title}${rows[0] ? `, first ${rows[0].name} ${rows[0].text}` : ""}`);
</script>

<!-- where the focus goes when what was pressed here gives way to the answer -->
<div class="section" role="group" aria-label="Answer" tabindex="-1" data-next>
  <p class="sr" role="status">{said}</p>
  {#if failed}
    <p class="tv-alert" role="alert">{failed.why} {failed.advice}</p>
    {#if failed.again}<Button label="Try again" variant="quiet" size="compact" onclick={onretry} />{/if}
  {:else if empty}
    <p aria-hidden="true">{unanswered}</p>
  {:else if answer}
    <ShareMeter {title} limit={ms(answer.ms)} shares={rows} {marked} {onmark} />
    {#if detects && !all}
      <p>Nothing was found in this photo.</p>
    {:else if detects && !found.length}
      <p>Nothing at or above {limit}%. Lower the limit below to see the {all} found.</p>
    {/if}
    {#if rows.length}<p class="tv-type-muted">The percent is the model's own estimate.</p>{/if}
    {#if photo && !photo.own}<a class="tv-text-link" href={photo.url} download={photo.name}>Save the sent picture</a>{/if}
  {:else}
    <p class="tv-type-muted">{waiting}</p>
    {#if onstop}<TakingLong {onstop} />{/if}
  {/if}
</div>
{#if detects}
  <div class="section">
    <Slider label="Hide weak results" bind:value={limit} min={0} max={99} valueText="below {limit}%" />
  </div>
{/if}
<div class="section">
  <CodeCall task={model.task} model={model.id} file={photo && !(sample && photo.name === SAMPLE && !photo.own) ? photo.name : null} {sample} {origin} />
</div>
{#if model.state === "loaded" && model.runs_on}
  <div class="section"><RunsOn {model} {engineDevice} /></div>
{/if}

<style>
  .section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-3);
    padding: var(--tv-space-4);
    border-bottom: 1px solid var(--tv-border-glass);
  }

  .section:last-child {
    border-bottom: 0;
  }

  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
