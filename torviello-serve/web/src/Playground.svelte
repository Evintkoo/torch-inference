<!-- Copyright (c) 2026 Torviello. -->
<!-- Try a photo on a model. With no model on disk this is the first start. -->
<script lang="ts" module>
  export interface Photo {
    turn: number;
    file: File;
    url: string;
    note: string;
    /** The sent file is one the person has on disk under this name. */
    own: boolean;
  }

  export interface Answer {
    key: string;
    ms: number;
    predictions: import("./api").Prediction[];
    detections: import("./api").Detection[];
  }

  /** One answered request of this page, enough to show it again. */
  export interface Entry {
    photo: Photo;
    model: string;
    answer: Answer;
  }
</script>

<script lang="ts">
  import { untrack } from "svelte";

  import AppScreen from "@torviello/design/src/layout/AppScreen.svelte";
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import FileDrop from "@torviello/design/src/ui/molecules/FileDrop.svelte";
  import MenuButton from "@torviello/design/src/ui/molecules/MenuButton.svelte";
  import PictureBoxes from "@torviello/design/src/ui/molecules/PictureBoxes.svelte";

  import { ApiError, type Api, type Model, type Task } from "./api";
  import type { Controls } from "./controls";
  import Details from "./Details.svelte";
  import { bytes, percent } from "./format";
  import { firstOffer, onDisk, recommended } from "./models";
  import Offer from "./Offer.svelte";
  import { prepare } from "./picture";
  import SearchButton from "./SearchButton.svelte";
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
    /** The address of the sample photo; none in a test without one. */
    sample: string;
    onchoose: (model: string) => void;
    onsearch: () => void;
    /** The photo on view, so that its address is kept. */
    onphoto: (photo: Photo | null) => void;
    /** A request of this page was answered or refused. */
    onrequest: (id: string | null, entry: Entry | null) => void;
    /** The request on view, or "". */
    onview: (id: string) => void;
  }

  let { api, models, controls, chosen, active, origin, sample, onchoose, onsearch, onphoto, onrequest, onview }: Props = $props();

  const ACCEPT = "image/*,.jpg,.jpeg,.png,.webp,.gif,.avif,.bmp,.heic,.heif,.tif,.tiff";
  const OFFERS: { task: Task; title: string }[] = [
    { task: "classification", title: "Name what is in a photo" },
    { task: "detection", title: "Find objects in a photo" },
  ];
  const NOTES = { loaded: "Loaded", ready: "Not loaded", loading: "Loading", downloading: "Downloading", absent: "", failed: "" };

  let photo = $state.raw<Photo | null>(null);
  let refusal = $state("");
  let several = $state("");
  let answer = $state.raw<Answer | null>(null);
  let requestId = $state("");
  /** `again`: asking once more, or loading the model again, can help. */
  let failure = $state.raw<{ key: string; why: string; again: boolean } | null>(null);
  let limit = $state(50);
  let marked = $state<number | null>(null);
  let slow = $state(false);
  let dragging = $state(false);
  let picker: HTMLInputElement;

  const available = $derived(onDisk(models ?? []));
  const model = $derived(
    available.find((m) => m.id === chosen) ?? available.find((m) => m.state === "loaded") ?? available[0] ?? null,
  );
  const first = $derived(models ? firstOffer(models) : null);
  const offers = $derived(
    OFFERS.flatMap(({ task, title }) => {
      const offered = recommended(models ?? [], task);
      return offered && !available.some((m) => m.task === task) ? [{ title, model: offered }] : [];
    }),
  );
  const items = $derived(
    [...available, ...(models ?? []).filter((m) => !available.includes(m))].map((m) => ({
      id: m.id,
      label: m.name,
      note: NOTES[m.state] || `${bytes(m.size_bytes)} to download`,
      about: m.description,
      checked: m.id === model?.id,
    })),
  );

  /** One photo on one model; empty while there is nothing to ask. */
  const key = $derived(photo && model ? `${photo.turn} ${model.id}` : "");
  const shown = $derived(answer?.key === key ? answer : null);
  const failed = $derived(failure?.key === key ? failure : null);
  const waiting = $derived(!!key && !shown && !failed && controls.up && model?.state === "loaded");
  // the surest first
  const found = $derived(
    (shown?.detections ?? []).filter((d) => Math.round(d.confidence * 100) >= limit).toSorted((a, b) => b.confidence - a.confidence),
  );
  const boxes = $derived(found.map((d) => ({ ...d.box, label: `${d.label} ${percent(d.confidence)}` })));
  const stands = $derived(
    !photo ? "The answer appears here. Add a photo to see it."
      : model?.state === "loading" ? "The model is loading."
      : model?.state !== "loaded" ? "Load the model to read this photo." : "",
  );

  $effect(() => void onview(shown ? requestId : ""));

  // a sign of waiting only when the wait is long enough to be one
  $effect(() => {
    if (!waiting) return void (slow = false);
    const timer = setTimeout(() => (slow = true), 300);
    return () => clearTimeout(timer);
  });

  let asked = "";

  // a failure is about the moment it happened: ask again once things changed
  $effect(() => {
    if (!failure || (controls.up && model?.state === "loaded")) return;
    failure = null;
    asked = "";
  });

  function retry(): void {
    if (key && model?.state === "loaded" && controls.up) void infer(key, model, photo!);
  }

  $effect(() => {
    if (!key || !controls.up || model?.state !== "loaded") return;
    untrack(() => key !== asked && void infer(key, model!, photo!));
  });

  async function infer(mine: string, on: Model, of: Photo): Promise<void> {
    asked = mine;
    marked = null;
    failure = null;
    try {
      const none = { predictions: [], detections: [] };
      const got = on.task === "detection" ? await api.detect(on.id, of.file) : await api.classify(on.id, of.file);
      const given: Answer = { ...none, ...got, key: mine, ms: got.latency_ms };
      if (mine === asked) [answer, requestId] = [given, got.request_id];
      onrequest(got.request_id, { photo: of, model: on.id, answer: given });
    } catch (error) {
      const status = error instanceof ApiError ? error.status : null;
      // a picture that is refused stays refused
      const again = status === null || status >= 500 || status === 404 || status === 409;
      if (mine === asked) failure = { key: mine, why: (error as Error).message, again };
      onrequest(error instanceof ApiError ? error.requestId : null, null);
    }
  }

  let turn = 0;

  function set(next: Photo | null): void {
    photo = next;
    marked = null;
    onphoto(next);
  }

  async function take(source: File, own: boolean): Promise<void> {
    const mine = ++turn;
    refusal = several = "";
    try {
      const { file, note } = await prepare(source);
      if (mine !== turn) return;
      set({ turn: mine, file, note, url: URL.createObjectURL(file), own: own && file === source });
    } catch (error) {
      if (mine !== turn) return;
      set(null);
      refusal = (error as Error).message;
    }
  }

  /** Brings back a photo and its answer without asking again. */
  export function recall(id: string, entry: Entry): void {
    asked = entry.answer.key;
    refusal = several = "";
    failure = null;
    [answer, requestId] = [entry.answer, id];
    set(entry.photo);
    onchoose(entry.model);
  }

  export function add(): void {
    if (!picker.disabled) picker.click();
  }

  export async function trySample(): Promise<void> {
    if (!sample || !controls.up || !model) return;
    try {
      const data = await (await fetch(sample)).blob();
      await take(new File([data], "sample-team.jpg", { type: "image/jpeg" }), false);
    } catch {
      refusal = "The sample photo could not be read. Add a photo of your own.";
    }
  }

  const canTake = () => active && controls.up && !!model;

  function onpaste(event: ClipboardEvent): void {
    const file = event.clipboardData?.files[0];
    if (!file || !canTake()) return;
    event.preventDefault();
    void take(file, false);
  }

  // a file can be dropped anywhere while this screen is on view; unhandled, the
  // browser would leave the page for it
  function ondragover(event: DragEvent): void {
    if (!active || !event.dataTransfer?.types.includes("Files")) return;
    event.preventDefault();
    dragging = canTake() && !!photo;
  }

  function ondrop(event: DragEvent): void {
    dragging = false;
    const files = event.dataTransfer?.files;
    if (!active || !files?.length || event.defaultPrevented) return;
    event.preventDefault();
    if (!canTake()) return;
    void take(files[0]!, true).then(() => {
      if (files.length > 1) several = `Only the first file, ${files[0]!.name}, is used.`;
    });
  }

  function onchange(event: Event & { currentTarget: HTMLInputElement }): void {
    const file = event.currentTarget.files?.[0];
    // the same file can be picked again
    event.currentTarget.value = "";
    if (file) void take(file, true);
  }

  function choose(id: string): void {
    const picked = models?.find((m) => m.id === id);
    if (!picked || !available.includes(picked)) return void (location.hash = address("models", id));
    onchoose(id);
    if (picked.state === "ready" && controls.up) controls.run(id, "load");
  }
</script>

<svelte:window {onpaste} {ondragover} {ondrop} ondragleave={(e) => !e.relatedTarget && (dragging = false)} />

{#snippet bar()}
  {#if model}
    <MenuButton name="Model" text={model.name} {items} ready={model.state === "loaded"} onpick={choose}
      state={model.state === "loaded" ? "" : model.state === "loading" ? "loading" : "not loaded"} />
    {#if model.state === "loaded"}
      <span class="does tv-type-muted">{model.description}</span>
    {:else}
      <span class="state tv-type-muted">{model.state === "loading" ? "Loading" : "Not loaded"}</span>
      {#if model.state === "ready"}
        <Button label="Load" variant="quiet" size="compact" disabled={!controls.up || !!controls.pending[model.id]} onclick={() => controls.run(model.id, "load")} />
      {/if}
    {/if}
    <span class="why" role="alert">{controls.errors[model.id] ?? ""}</span>
  {:else}
    <h1>Playground</h1>
  {/if}
  <span class="space"></span>
  <SearchButton onclick={onsearch} />
  {#if model}
    <Button label="Add photo" size="compact" disabled={!controls.up} onclick={add} />
  {/if}
  <input bind:this={picker} data-add type="file" accept={ACCEPT} disabled={!controls.up || !model} hidden {onchange} />
{/snippet}

{#snippet work()}
  {#if first}
    <div class="middle">
      <div class="first">
        <h2>Try your first model</h2>
        <p class="tv-type-muted">One small model is enough to start. It is downloaded once, then everything runs on this computer.</p>
        <Offer title="Name what is in a photo" model={first} {controls} />
      </div>
    </div>
  {:else if !models}
    <p class="middle tv-type-muted soon">Looking for models…</p>
  {:else if !model}
    <div class="middle">
      <p>No model is on this computer yet. <a class="tv-text-link" href={address("models")}>Get one on the Models screen</a></p>
    </div>
  {:else if photo}
    <div class="stage">
      <div class="stage__picture">
        <PictureBoxes src={photo.url} alt={photo.file.name} {boxes} fit {marked} onmark={(i) => (marked = i)} />
        {#if slow}<p class="stage__wait" role="status">Reading the photo…</p>{/if}
      </div>
      {#if photo.note || several}<p class="tv-type-muted">{photo.note} {several}</p>{/if}
      {#if dragging}<div class="stage__drop tv-semibold">Drop to run it</div>{/if}
    </div>
  {:else}
    <div class="stage">
      <div class="stage__empty">
        <FileDrop label="Add a photo" hint="JPEG or PNG. Drop it here, choose it, or paste it." accept={ACCEPT} disabled={!controls.up} onfile={(file) => take(file, true)} />
      </div>
      <p class="why" role="alert">{refusal}</p>
      {#if sample}<Button label="Try a sample photo" variant="quiet" size="compact" disabled={!controls.up} onclick={trySample} />{/if}
    </div>
  {/if}
{/snippet}

{#snippet details()}
  {#if model}
    <Details {model} answer={shown} {found} all={shown?.detections.length ?? 0} bind:limit {marked} onmark={(i) => (marked = i)}
      waiting={slow ? "Reading the photo…" : stands} {failed} onretry={retry} photo={photo && { name: photo.file.name, url: photo.url, own: photo.own }} {origin} />
  {/if}
  {#each offers as offer (offer.model.id)}
    <div class="offer"><Offer title={offer.title} model={offer.model} {controls} /></div>
  {/each}
{/snippet}

<AppScreen label="Playground" {bar} details={first || !model ? undefined : details}>
  {@render work()}
</AppScreen>

<style>
  h1 {
    margin: 0;
    font-size: var(--tv-size-base);
  }

  .space {
    margin-left: auto;
  }

  .does {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .why {
    min-width: 0;
    margin: 0;
    color: var(--tv-accent-orange-light);
    overflow-wrap: anywhere;
  }

  .why:empty {
    display: none;
  }

  .middle {
    display: grid;
    place-items: center;
    box-sizing: border-box;
    min-height: 100%;
    margin: 0;
    padding: var(--tv-space-4);
    text-align: center;
  }

  .first {
    display: grid;
    gap: var(--tv-space-3);
    width: min(100%, 26rem);
    text-align: left;
  }

  .first h2,
  .first p {
    margin: 0;
  }

  .soon {
    animation: soon 0s 300ms backwards;
  }

  @keyframes soon {
    from {
      visibility: hidden;
    }
  }

  .stage {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--tv-space-2);
    box-sizing: border-box;
    height: 100%;
    padding: var(--tv-space-4);
  }

  .stage p {
    margin: 0;
  }

  .stage p:empty {
    display: none;
  }

  .stage__picture {
    position: relative;
    flex: 1;
    align-self: stretch;
    min-height: 0;
  }

  .stage__picture .stage__wait {
    position: absolute;
    bottom: var(--tv-space-3);
    left: var(--tv-space-3);
    padding: var(--tv-space-1) var(--tv-space-3);
    border-radius: var(--tv-radius-control);
    background: var(--tv-surface-elevated);
  }

  .stage__empty {
    display: grid;
    flex: 1;
    align-self: stretch;
    min-height: 220px;
  }

  /* the drop area is the whole middle */
  .stage__empty :global(.tv-drop) {
    display: grid;
    grid-template-rows: minmax(0, 1fr) auto;
  }

  .stage__empty :global(.tv-drop__zone) {
    align-content: center;
  }

  .stage__drop {
    position: absolute;
    inset: var(--tv-space-3);
    display: grid;
    place-items: center;
    border: 2px dashed var(--tv-action-primary);
    border-radius: var(--tv-radius-panel);
    background: color-mix(in srgb, var(--tv-surface-base) 88%, transparent);
    pointer-events: none;
    font-size: var(--tv-size-md);
  }

  .offer {
    padding: var(--tv-space-4);
    border-top: 1px solid var(--tv-border-glass);
  }

  @media (max-width: 820px) {
    /* the hollow dot and Load say it; the name keeps the room */
    .does,
    .state {
      display: none;
    }

    .stage {
      height: auto;
      padding: var(--tv-space-3);
    }

    /* the photo takes the width; its height follows its shape */
    .stage__picture {
      flex: none;
      height: min(70dvh, 100vw);
    }
  }
</style>
