<!-- Copyright (c) 2026 Torviello. -->
<!-- Try a photo on a model. With no model on disk this is the first start. -->
<script lang="ts">
  import { untrack } from "svelte";

  import Heading from "@torviello/design/src/typography/Heading.svelte";
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import FileDrop from "@torviello/design/src/ui/molecules/FileDrop.svelte";
  import PictureBoxes from "@torviello/design/src/ui/molecules/PictureBoxes.svelte";
  import SelectField from "@torviello/design/src/ui/molecules/SelectField.svelte";
  import StatusPill from "@torviello/design/src/ui/molecules/StatusPill.svelte";

  import type { Api, Detection, Model, Prediction, Task } from "./api";
  import type { Controls } from "./controls";
  import { percent } from "./format";
  import { firstOffer, onDisk, recommended } from "./models";
  import Offer from "./Offer.svelte";
  import { prepare } from "./picture";
  import Results from "./Results.svelte";
  import { address } from "./route";

  interface Props {
    api: Api;
    models: readonly Model[] | null;
    controls: Controls;
    /** The model named by the address, if any. */
    chosen: string;
    /** This screen is the one on view. */
    active: boolean;
    origin: string;
  }

  let { api, models, controls, chosen, active, origin }: Props = $props();

  const ACCEPT = "image/*,.jpg,.jpeg,.png,.webp,.gif,.avif,.bmp,.heic,.heif,.tif,.tiff";
  const TASKS: { task: Task; verb: string; title: string }[] = [
    { task: "classification", verb: "classify", title: "Name what is in a photo" },
    { task: "detection", verb: "detect", title: "Find objects in a photo" },
  ];

  interface Photo {
    turn: number;
    file: File;
    url: string;
    note: string;
    /** The sent file is one the person has on disk under this name. */
    own: boolean;
  }

  interface Answer {
    key: string;
    ms: number;
    predictions: Prediction[];
    detections: Detection[];
  }

  let photo = $state.raw<Photo | null>(null);
  let refusal = $state("");
  let answer = $state.raw<Answer | null>(null);
  let failure = $state.raw<{ key: string; why: string } | null>(null);

  const available = $derived(onDisk(models ?? []));
  const model = $derived(
    available.find((m) => m.id === chosen) ?? available.find((m) => m.state === "loaded") ?? available[0] ?? null,
  );
  const first = $derived(models ? firstOffer(models) : null);
  const offers = $derived(
    TASKS.flatMap(({ task, title }) => {
      const offered = recommended(models ?? [], task);
      return offered && !available.some((m) => m.task === task) ? [{ title, model: offered }] : [];
    }),
  );
  const options = $derived(
    available.map((m) => ({ value: m.id, label: `${m.name} (${TASKS.find((t) => t.task === m.task)!.verb})` })),
  );

  /** One photo on one model; empty while there is nothing to ask. */
  const key = $derived(photo && model ? `${photo.turn} ${model.id}` : "");
  const shown = $derived(answer?.key === key ? answer : null);
  const failed = $derived(failure?.key === key ? failure.why : "");
  const waiting = $derived(!!key && !shown && !failed && controls.up && model?.state === "loaded");
  const boxes = $derived(
    (shown?.detections ?? []).map((d) => ({ ...d.box, label: `${d.label} ${percent(d.confidence)}` })),
  );

  let asked = "";

  $effect(() => {
    if (!key || !controls.up || model?.state !== "loaded") return;
    untrack(() => key !== asked && void infer(key, model!, photo!.file));
  });

  async function infer(mine: string, on: Model, file: File): Promise<void> {
    asked = mine;
    try {
      const none = { predictions: [], detections: [] };
      const found = on.task === "detection" ? await api.detect(on.id, file) : await api.classify(on.id, file);
      if (mine === asked) answer = { ...none, ...found, key: mine, ms: found.latency_ms };
    } catch (error) {
      if (mine === asked) failure = { key: mine, why: (error as Error).message };
    }
  }

  let turn = 0;

  async function take(source: File, own: boolean): Promise<void> {
    const mine = ++turn;
    refusal = "";
    try {
      const { file, note } = await prepare(source);
      if (mine !== turn) return;
      forget();
      photo = { turn: mine, file, note, url: URL.createObjectURL(file), own: own && file === source };
    } catch (error) {
      if (mine !== turn) return;
      forget();
      photo = null;
      refusal = (error as Error).message;
    }
  }

  function forget(): void {
    if (photo) URL.revokeObjectURL(photo.url);
  }

  function onpaste(event: ClipboardEvent): void {
    const file = event.clipboardData?.files[0];
    if (!active || !file || !controls.up || !model) return;
    event.preventDefault();
    void take(file, false);
  }

  function choose(id: string): void {
    location.hash = address("playground", id);
    if (available.some((m) => m.id === id && m.state === "ready") && controls.up) controls.run(id, "load");
  }
</script>

<svelte:window {onpaste} />

{#if first}
  <div class="first">
    <Heading lines={["Try your first model"]} variant="page" />
    <p class="tv-size-md tv-type-muted">
      One small model is enough to start. It is downloaded once, then everything runs on this computer.
    </p>
    <Offer title="Name what is in a photo" model={first} {controls} />
  </div>
{:else}
  <Heading lines={["Playground"]} variant="page" />
  {#if !models}
    <p class="tv-type-muted">Looking for models…</p>
  {:else if model}
    <div class="pick">
      <div class="pick__model">
        <SelectField id="model" label="Model" {options} value={model.id} onchange={choose} />
      </div>
      {#if model.state !== "loaded"}
        <div class="pick__state">
          <StatusPill state={model.state === "loading" ? "busy" : "off"} label={model.state === "loading" ? "Loading" : "Not loaded"} />
          {#if model.state === "ready"}
            <Button label="Load" disabled={!controls.up || !!controls.pending[model.id]} onclick={() => controls.run(model.id, "load")} />
          {/if}
        </div>
      {/if}
    </div>
    <p class="why tv-size-sm" role="alert">{controls.errors[model.id] ?? ""}</p>

    <div class="try">
      <div class="try__photo">
        <FileDrop
          label={photo ? "Try another photo" : "Add a photo"}
          hint="JPEG or PNG. Drop it here, choose it, or paste it."
          accept={ACCEPT}
          disabled={!controls.up}
          onfile={(file) => take(file, true)}
        />
        <p class="why tv-size-sm" role="alert">{refusal}</p>
        {#if photo}
          <PictureBoxes src={photo.url} alt={photo.file.name} {boxes} />
          {#if photo.note}<p class="tv-type-meta">{photo.note}</p>{/if}
        {/if}
      </div>
      <div class="try__answer">
        <p class="tv-type-muted" role="status">{waiting ? "Reading the photo…" : ""}</p>
        <p class="why" role="alert">{failed}</p>
        {#if shown && photo}
          <Results task={model.task} model={model} answer={shown} file={photo.file} url={photo.url} own={photo.own} {origin} />
        {:else if !waiting && !failed}
          <p class="tv-type-muted">{photo ? "" : "The answer appears here."}</p>
        {/if}
      </div>
    </div>
  {:else if !offers.length}
    <p>No model is on this computer yet. <a class="tv-text-link" href={address("models")}>Get one on the Models screen</a></p>
  {/if}
  {#if offers.length}
    <div class="offers">
      {#each offers as offer (offer.model.id)}
        <Offer title={offer.title} model={offer.model} {controls} />
      {/each}
    </div>
  {/if}
{/if}

<style>
  .first {
    max-width: 44rem;
    margin-inline: auto;
  }

  .pick {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 var(--tv-space-6);
  }

  .pick__model {
    flex: 0 1 28rem;
    min-width: 0;
  }

  .pick__state {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-4);
  }

  .why {
    margin: 0 0 var(--tv-space-4);
    color: var(--tv-accent-orange-light);
    overflow-wrap: anywhere;
  }

  .why:empty,
  p[role="status"]:empty {
    margin: 0;
  }

  .try {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 24rem), 1fr));
    gap: var(--tv-space-8);
    align-items: start;
  }

  .try > div {
    min-width: 0;
  }

  .try__photo {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-4);
  }

  .try__photo .why:empty {
    display: none;
  }

  .offers {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 22rem), 1fr));
    gap: var(--tv-space-6);
    margin-top: var(--tv-space-12);
  }
</style>
