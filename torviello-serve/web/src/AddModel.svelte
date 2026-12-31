<!-- Copyright (c) 2026 Torviello. -->
<!-- Add a model file of your own. The page reads the file and its config files
     and says what it found and what it guessed; nothing known is asked. -->
<script lang="ts">
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import TextButton from "@torviello/design/src/ui/atoms/TextButton.svelte";
  import FileDrop from "@torviello/design/src/ui/molecules/FileDrop.svelte";
  import SelectField from "@torviello/design/src/ui/molecules/SelectField.svelte";
  import TextField from "@torviello/design/src/ui/molecules/TextField.svelte";

  import { importForm, labels as labelsOf, lines } from "./add";
  import { Lost, UNSURE, type Api, type Model, type Task } from "./api";
  import { describeModel, modelName, type Changes, type Json, type Told } from "./facts";
  import { PRESETS, type Preset } from "./models";
  import type { Controls } from "./controls";
  import { readOnnx, type OnnxInfo } from "./onnx";
  import TakingLong from "./TakingLong.svelte";

  interface Props {
    api: Api;
    controls: Controls;
    /** Addresses of the usual names, fetched when a model needs them. */
    usual: { imagenet: string; coco: string };
    onadded: (model: Model) => Promise<void>;
    onclose: () => void;
  }

  let { api, controls, usual, onadded, onclose }: Props = $props();
  const up = $derived(controls.up);

  const TASKS = [
    { value: "classification", label: "Names what is in a photo" },
    { value: "detection", label: "Finds objects in a photo" },
  ];
  const PREPARATIONS = [{ value: "", label: "As shown above" }, ...PRESETS];
  const CONFIGS = ["config.json", "preprocessor_config.json"];

  let picked = $state.raw<{ file: File; info: OnnxInfo } | null>(null);
  let configs = $state.raw<Record<string, Json>>({});
  let changes = $state.raw<Changes>({});
  let typed = $state<string | null>(null);
  // what is in the fields, as typed; only what can be used reaches the changes
  let namesText = $state<string | null>(null);
  let sizeText = $state<number | null | undefined>(undefined);
  let known = $state.raw<{ count: number; names: string[] } | null>(null);
  let open = $state(false);
  let reading = $state(false);
  let sending = $state(false);
  /** The import has taken longer than usual; it runs on, so it cannot be left. */
  let long = $state(false);
  let why = $state("");
  /** Set while the message says Serve was gone: the question last asked then. */
  let lostAt: number | null = null;
  let unread = $state("");
  /** The count whose usual names could not be fetched. */
  let lost = $state(0);
  let input = $state<HTMLInputElement>();
  let turn = 0;

  const described = $derived(picked && describeModel(picked.info, configs["config.json"], configs["preprocessor_config.json"], changes));
  const facts = $derived(described && !("refused" in described) ? described : null);
  const name = $derived(typed?.trim() || (picked ? modelName(picked.file.name, configs["config.json"]) : ""));
  /** The usual names fit 1,000 ImageNet answers or 80 kinds of object. */
  const wanted = $derived(
    !facts || facts.names ? 0
      : facts.task.v === "classification" && facts.classes === 1000 ? 1000
      : facts.task.v === "detection" && facts.classes === 80 ? 80 : 0,
  );
  const names = $derived<Told<string[]> | null>(
    facts?.names ?? (known && known.count === wanted ? { v: known.names, from: "guess" } : null),
  );
  const shown = $derived(facts ? lines(facts, names) : []);
  const guessed = $derived(shown.filter((line) => line.guess).length);
  // the count waits for the usual names, so that it is said once
  const naming = $derived(!!wanted && known?.count !== wanted && lost !== wanted);
  const sent = $derived(facts ? labelsOf(facts, names) : null);
  const usable = (v: unknown): v is number => typeof v === "number" && Number.isInteger(v) && v >= 1 && v <= 4096;
  const sizeError = $derived(sizeText === undefined || usable(sizeText) ? "" : "Enter a whole number from 1 to 4096.");

  // Fields that have been shown never close by themselves: typing a name may
  // make the model addable, and the field must stay under the person's hands.
  const needed = $derived(!!facts && !sent);
  // each chosen model is asked about, also one after another that needed it
  $effect(() => {
    if (picked && needed) open = true;
  });

  $effect(() => {
    const count = wanted;
    if (!count || known?.count === count || lost === count) return;
    void fetch(count === 80 ? usual.coco : usual.imagenet)
      .then((r) => (r.ok ? r.text() : Promise.reject(new Error())))
      .then((text) => (known = { count, names: text.trim().split("\n") }))
      .catch(() => (lost = count));
  });

  /** The form as it was when it was added: the same is not added twice. */
  const inputs = $derived([picked, configs, changes, typed]);
  let addedAs = $state.raw<unknown>(null);

  function forget(): void {
    picked = null;
    configs = {};
    changes = {};
    typed = null;
    namesText = null;
    sizeText = undefined;
    open = false;
  }

  async function parse(file: File): Promise<Json> {
    if (file.size > 5_000_000) throw new Error("too large");
    return JSON.parse(await file.text()) as Json;
  }

  async function take(files: File[]): Promise<void> {
    const mine = ++turn;
    const model = files.find((f) => /\.onnx$/i.test(f.name));
    const read: Record<string, Json> = {};
    const failed: string[] = [];
    reading = true;
    for (const file of files.filter((f) => CONFIGS.includes(f.name))) {
      try {
        read[file.name] = await parse(file);
      } catch {
        failed.push(`${file.name} could not be read, so it is not used.`);
      }
    }
    let info: OnnxInfo | null = null;
    let refused = "";
    if (model) {
      try {
        info = await readOnnx(model);
        const first = describeModel(info, null, null);
        if ("refused" in first) refused = first.refused;
      } catch {
        refused = "This is not a complete ONNX file.";
      }
    }
    if (mine !== turn) return;
    reading = false;
    unread = failed.join(" ");
    lost = 0;
    // another model starts afresh; config files chosen before the first one stay
    const together = { ...(model && picked ? {} : configs), ...read };
    // a config can show that the picture cannot be prepared
    const next = info ?? picked?.info;
    if (!refused && next) {
      const whole = describeModel(next, together["config.json"], together["preprocessor_config.json"]);
      if ("refused" in whole) refused = whole.refused;
    }
    // another model that is refused leaves the earlier one as it was; config files
    // that make this model unusable take it with them
    why = refused && model && picked ? `${model.name} is not used. ${refused}` : refused;
    if (refused) return model ? undefined : forget();
    if (model) {
      forget();
      configs = together;
      picked = { file: model, info: info! };
    } else {
      configs = { ...configs, ...read };
      if (!picked) why = Object.keys(read).length ? "Now add the .onnx file itself." : "Choose the .onnx file itself.";
    }
  }

  function change(next: Partial<Changes>): void {
    changes = { ...changes, ...next };
  }

  async function add(): Promise<void> {
    if (!picked || !facts || !sent || sizeError || sending || addedAs === inputs) return;
    sending = true;
    why = "";
    lostAt = null;
    const timer = setTimeout(() => (long = true), api.patience);
    try {
      const added = await api.importModel(importForm(picked.file, name, facts, sent));
      addedAs = inputs;
      await onadded(added);
    } catch (error) {
      why = (error as Error).message;
      if (error instanceof Lost) lostAt = controls.asked();
    }
    clearTimeout(timer);
    long = false;
    sending = false;
  }

  // Serve has answered since, whatever its engine does
  $effect(() => {
    if (controls.answered <= (lostAt ?? Infinity)) return;
    why = UNSURE;
    lostAt = null;
  });

  // files can be dropped anywhere while this is open
  function ondragover(event: DragEvent): void {
    if (event.dataTransfer?.types.includes("Files")) event.preventDefault();
  }

  function ondrop(event: DragEvent): void {
    const files = event.dataTransfer?.files;
    if (!files?.length || event.defaultPrevented) return;
    event.preventDefault();
    if (up && !sending) void take(Array.from(files));
  }

  function onchange(event: Event & { currentTarget: HTMLInputElement }): void {
    const files = Array.from(event.currentTarget.files ?? []);
    event.currentTarget.value = "";
    if (files.length) void take(files);
  }
</script>

<svelte:window {ondragover} {ondrop} />

<section class="add" aria-label="Add your own" tabindex="-1" data-region>
  <div class="section">
    <div class="top">
      <h2 tabindex="-1">{facts ? name : "Add your own"}</h2>
      <span data-close="add"><Button label="Close" variant="quiet" size="compact" onclick={onclose} /></span>
    </div>
    {#if facts}
      <span class="act"><Button label="Add model" size="compact" disabled={!up || sending || !sent || !!sizeError || reading || addedAs === inputs} onclick={add} /></span>
      {#if !open && sizeError}<p class="tv-alert">Side of the picture: {sizeError}</p>{/if}
      {#if !sent}<p class="tv-alert">Add the names, one per line, to add this model.</p>{/if}
      <p class="tv-type-muted" role="status">
        {#if sending}Adding the model and trying it once…
        {:else if naming}
        {:else if guessed}{guessed} {guessed === 1 ? "answer is a guess" : "answers are guesses"}. Serve tries the model once before adding it, but a wrong guess can still give wrong answers. Check them with one photo.
        {:else}Nothing is guessed. Serve tries the model once before adding it.{/if}
      </p>
      {#if long}<TakingLong />{/if}
    {:else}
      <div class="files">
        <FileDrop label="Choose a model file" accept=".onnx,.json" multiple disabled={!up} onfiles={take}
          hint="One .onnx file. If it came with config.json and preprocessor_config.json, choose them too: then less has to be guessed." />
      </div>
    {/if}
    <input bind:this={input} data-files type="file" accept=".onnx,.json" multiple hidden disabled={!up || sending} {onchange} />
    <p class="tv-alert" role="alert">{[why, unread, wanted && lost === wanted ? "The usual names could not be loaded." : "", facts?.problem].filter(Boolean).join(" ")}</p>
    {#if reading}<p class="soon tv-type-muted" role="status">Reading the file…</p>{/if}
  </div>
  {#if facts}
    <div class="section facts">
      {#each shown as line, i (i)}
        <div class="fact">
          <span>{line.text}</span>
          <small class="tv-type-muted" data-guess={line.guess || undefined}>{line.note}</small>
        </div>
      {/each}
    </div>
    <div class="section">
      <div class="more">
        <TextButton tone="plain" aria-expanded={open} onclick={() => (open = !open)}>{open ? "Hide the details" : "Change something"}</TextButton>
        <TextButton tone="plain" onclick={() => input?.click()}>Add its config files</TextButton>
      </div>
      {#if open}
        <div class="fields">
          <TextField label="Name" bind:value={() => typed ?? name, (v) => (typed = String(v ?? ""))} />
          <SelectField id="add-task" label="What it does" options={TASKS} value={facts.task.v} onchange={(v) => change({ task: v as Task })} />
          <TextField label="Side of the picture it reads, in pixels" type="number" min={1} max={4096} error={sizeError}
            bind:value={() => (sizeText === undefined ? facts!.size.v : sizeText), (v) => {
              sizeText = v as number | null;
              if (usable(v)) change({ size: v });
            }} />
          <SelectField id="add-preparation" label="How pictures are prepared" options={PREPARATIONS} value={changes.preset ?? ""}
            onchange={(v) => change({ preset: (v || undefined) as Preset | undefined })} />
          <TextField label="Names, one per line" type="multiline"
            bind:value={() => namesText ?? names?.v.join("\n") ?? "", (v) => {
              namesText = String(v ?? "");
              const list = String(v ?? "").split("\n").map((n) => n.trim()).filter(Boolean);
              change({ names: list.length ? list : undefined });
            }} />
        </div>
      {/if}
    </div>
  {/if}
</section>

<style>
  .section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-3);
    padding: var(--tv-space-4);
    border-bottom: 1px solid var(--tv-border-glass);
    overflow-wrap: anywhere;
  }

  .section:last-child {
    border-bottom: 0;
  }

  .top,
  .more {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: var(--tv-space-3);
  }

  .more {
    gap: var(--tv-space-1);
  }

  h2,
  p {
    margin: 0;
  }

  h2 {
    min-width: 0;
    font-size: var(--tv-size-base);
  }

  .act {
    display: grid;
  }

  .facts {
    gap: 0;
  }

  .fact {
    display: grid;
    padding: var(--tv-space-2) 0;
    border-bottom: 1px solid var(--tv-border-glass);
  }

  .fact:last-child {
    border-bottom: 0;
  }

  [data-guess] {
    color: var(--tv-accent-orange-light);
  }

  .soon {
    animation: soon 0s 300ms backwards;
  }

  @keyframes soon {
    from {
      visibility: hidden;
    }
  }

  /* the select's border is read; a phone zooms into a field with smaller text */
  .fields :global(select) {
    border-color: var(--tv-text-muted);
  }

  @media (max-width: 820px) {
    .fields :global(input),
    .fields :global(textarea),
    .fields :global(select) {
      font-size: var(--tv-size-base);
    }
  }
</style>
