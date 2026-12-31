<!-- Copyright (c) 2026 Torviello. -->
<!-- How another program on this computer asks a model: the address, calls ready
     to run, and what goes in and comes out. -->
<script lang="ts">
  import AppScreen from "@torviello/design/src/layout/AppScreen.svelte";
  import Waiting from "@torviello/design/src/ui/atoms/Waiting.svelte";
  import CopyText from "@torviello/design/src/ui/molecules/CopyText.svelte";
  import SelectField from "@torviello/design/src/ui/molecules/SelectField.svelte";

  import type { Model, Status, Task } from "./api";
  import CodeCall from "./CodeCall.svelte";
  import { onDisk } from "./models";
  import { address } from "./route";
  import SearchButton from "./SearchButton.svelte";

  interface Props {
    status: Status | null;
    models: readonly Model[] | null;
    onsearch: () => void;
  }

  let { status, models, onsearch }: Props = $props();

  const TASKS: [Task, string][] = [
    ["classification", "Name what is in a photo"],
    ["detection", "Find objects in a photo"],
  ];

  const origin = $derived(status ? `http://127.0.0.1:${status.port}` : "");
  let picked = $state<Partial<Record<Task, string>>>({});

  /** The models on this computer for a task, and the one the calls name. */
  const sections = $derived(
    TASKS.map(([task, title]) => {
      const here = onDisk(models ?? []).filter((m) => m.task === task);
      const model = here.find((m) => m.id === picked[task]) ?? here.find((m) => m.state === "loaded") ?? here[0] ?? null;
      return { task, title, here, model };
    }),
  );

  const rows = (list: [string, string][]) => list.map(([name, what]) => ({ name, what }));
  const SENT = rows([
    ["images or image", "The photo, a JPEG or PNG file. Classify calls it images, detect calls it image."],
    ["model_id", "Which model answers. It has to be loaded."],
    ["top_k", "Classify only, optional: how many best matches, 1 to 1000. Without it, 5."],
    ["confidence_threshold", "Detect only, optional: the lowest confidence kept, 0 to 1. Without it, 0.25."],
    ["iou_threshold", "Detect only, optional: how much two boxes of one kind may overlap, 0 to 1. Without it, 0.45."],
    ["max_detections", "Detect only, optional: the most boxes, 1 to 1000. Without it, 300."],
  ]);
  const ANSWERED = rows([
    ["data", "The result. Classify: one entry per photo, each with predictions, best first. Detect: detections, surest first."],
    ["label and score", "Classify: a name and the model's estimate from 0 to 1."],
    ["label and confidence", "Detect: a name and the model's estimate from 0 to 1, with class_id, the name's number."],
    ["box", "Detect: x and y of the top left corner, width and height, in pixels of your photo."],
    ["meta", "latency_ms is the time it took, model_id the model that answered, request_id a name for this request."],
  ]);
  const REFUSED = rows([
    ["429 Too many requests", "The engine is busy with all the requests it can take. Wait a moment, then send again."],
    ["503 Unavailable", "The model or the engine is not ready. Look at the engine's state and load the model, then send again."],
    ["Other errors", "The answer says why in words, in its field detail."],
  ]);
</script>

{#snippet bar()}
  <h1>API</h1>
  <span class="space"></span>
  <SearchButton onclick={onsearch} />
{/snippet}

{#snippet words(title: string, list: { name: string; what: string }[], code: boolean)}
  <div class="part">
    <h2>{title}</h2>
    <dl>
      {#each list as row (row.name)}
        <div>
          <dt class="tv-semibold" class:tv-mono={code}>{row.name}</dt>
          <dd class="tv-type-muted">{row.what}</dd>
        </div>
      {/each}
    </dl>
  </div>
{/snippet}

{#snippet details()}
  <div class="words">
    {@render words("What you send", SENT, true)}
    {@render words("What comes back", ANSWERED, true)}
    {@render words("When there is no answer", REFUSED, false)}
  </div>
{/snippet}

<AppScreen label="API" {bar} {details}>
  <div class="calls">
    {#if !status}
      <Waiting label="Asking Serve for its address…" />
    {:else}
      <div class="part">
        <h2>Your address</h2>
        <CopyText text={origin} label="Copy the address" />
        <p class="tv-type-muted">Only programs on this computer can use it: other computers cannot reach it, and web pages from elsewhere are refused.</p>
      </div>
      {#if models}
        {#each sections as section (section.task)}
          <div class="part">
            <h2>{section.title}</h2>
            {#if section.model}
              {#if section.here.length > 1}
                <SelectField id="api-{section.task}" label="Model in the calls" compact labelled
                  options={section.here.map((m) => ({ value: m.id, label: m.name }))} value={section.model.id}
                  onchange={(id) => (picked[section.task] = id)} />
              {/if}
              {#if section.model.state !== "loaded"}
                <p>{section.model.name} is not loaded, so a call is refused. <a class="tv-text-link" href={address("models", section.model.id)}>Load it on the Models screen</a></p>
              {/if}
              <CodeCall task={section.task} model={section.model.id} file="photo.jpg" {origin} scope="api-{section.task}-" />
            {:else}
              <p class="tv-type-muted">No model for this is on this computer. <a class="tv-text-link" href={address("models")}>Get one on the Models screen</a></p>
            {/if}
          </div>
        {/each}
      {:else}
        <Waiting label="Looking for models…" />
      {/if}
    {/if}
  </div>
</AppScreen>

<style>
  h1 {
    margin: 0;
    font-size: var(--tv-size-base);
  }

  h2,
  p {
    margin: 0;
    overflow-wrap: anywhere;
  }

  h2 {
    font-size: var(--tv-size-base);
  }

  .space {
    margin-left: auto;
  }

  .calls {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-8);
    max-width: 48rem;
    padding: var(--tv-space-4);
  }

  .part {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-3);
  }

  dl,
  dd {
    margin: 0;
  }

  dl div {
    padding: var(--tv-space-2) 0;
    border-bottom: 1px solid var(--tv-border-glass);
    overflow-wrap: anywhere;
  }

  .words {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-6);
    padding: var(--tv-space-4);
  }
</style>
