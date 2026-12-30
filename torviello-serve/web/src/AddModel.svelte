<!-- Copyright (c) 2026 Torviello. -->
<!-- Add an ONNX file of your own: the file and what the engine must know. -->
<script lang="ts">
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import FileDrop from "@torviello/design/src/ui/molecules/FileDrop.svelte";
  import SelectField from "@torviello/design/src/ui/molecules/SelectField.svelte";
  import TextField from "@torviello/design/src/ui/molecules/TextField.svelte";

  import type { Api } from "./api";
  import { preparation, PRESETS } from "./models";

  let { api, up, onadded }: { api: Api; up: boolean; onadded: () => void } = $props();

  const TASKS = [
    { value: "classification", label: "Classify: name what is in a photo" },
    { value: "detection", label: "Detect: find objects and their boxes" },
  ];

  let file = $state.raw<File | null>(null);
  let name = $state("");
  let task = $state("classification");
  let size = $state<number | null>(224);
  let preset = $state("imagenet");
  let labels = $state("");
  let tried = $state(false);
  let sending = $state(false);
  let refusal = $state("");
  let added = $state("");

  const missing = $derived({
    file: file ? "" : "Choose the ONNX file.",
    name: name.trim() ? "" : "Give the model a name.",
    size: size && size > 0 && Number.isInteger(size) ? "" : "Enter a whole number, such as 224.",
    labels: labels.trim() ? "" : "Enter the labels, one per line.",
  });

  function take(chosen: File): void {
    file = chosen;
    name ||= chosen.name.replace(/\.onnx$/i, "");
  }

  // each task has its usual size and preparation
  function retask(value: string): void {
    size = value === "detection" ? 640 : 224;
    preset = value === "detection" ? "detr" : "imagenet";
  }

  async function onsubmit(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    tried = true;
    refusal = added = "";
    if (sending || Object.values(missing).some(Boolean)) return;
    const form = new FormData();
    form.set("file", file!, file!.name);
    form.set("name", name.trim());
    form.set("task", task);
    form.set("size", String(size));
    form.set("preparation", JSON.stringify(preparation(preset, size!)));
    form.set("labels", labels.trim());
    sending = true;
    try {
      added = `${(await api.importModel(form)).name} was added.`;
      [file, name, labels, tried] = [null, "", "", false];
      onadded();
    } catch (error) {
      refusal = (error as Error).message;
    }
    sending = false;
  }
</script>

<section class="add">
  <h2 class="tv-type-title-sm">Add your own</h2>
  <form class="add__form tv-panel" novalidate {onsubmit}>
    <div class="add__file">
      <FileDrop label="Choose an ONNX file" hint="One .onnx file. It is copied into the model folder and checked by loading it." accept=".onnx" disabled={!up || sending} onfile={take} />
      <p class="tv-size-sm" role="status">{file ? `Chosen: ${file.name}` : ""}</p>
      {#if tried && missing.file}<p class="why tv-size-sm">{missing.file}</p>{/if}
    </div>
    <TextField label="Name" bind:value={name} hint="What the list shows." error={tried ? missing.name : ""} />
    <div>
      <SelectField id="add-task" label="What does it do?" options={TASKS} bind:value={task} onchange={retask} />
      <TextField label="Input size" type="number" min={1} bind:value={size} hint="The side of the square picture the model reads, in pixels." error={tried ? missing.size : ""} />
    </div>
    <div>
      <SelectField id="add-preparation" label="How are pictures prepared?" options={PRESETS} bind:value={preset} />
      <p class="tv-type-meta">
        Pick the family the model comes from. An ImageNet classifier gets the usual resize, crop and colour scaling.
        "none" only stretches the picture to the input size, with values from 0 to 1.
      </p>
    </div>
    <div class="add__wide">
      <TextField label="Labels" type="multiline" bind:value={labels} hint="One per line, in the order of the model's outputs." error={tried ? missing.labels : ""} />
    </div>
    <div class="add__wide">
      <p class="why tv-size-sm" role="alert">{refusal}</p>
      <div class="add__act">
        <Button label="Add model" type="submit" disabled={!up || sending} />
        <span class="tv-type-meta" role="status">{sending ? "Adding and checking the model…" : added}</span>
      </div>
    </div>
  </form>
</section>

<style>
  .add__form {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 20rem), 1fr));
    column-gap: var(--tv-space-8);
    align-items: start;
  }

  .add__form > div {
    min-width: 0;
  }

  .add__file,
  .add__wide {
    grid-column: 1 / -1;
  }

  p {
    margin: 0 0 var(--tv-space-4);
    overflow-wrap: anywhere;
  }

  p:empty {
    margin: 0;
  }

  .add__file {
    margin-bottom: var(--tv-space-4);
  }

  .why {
    color: var(--tv-accent-orange-light);
  }

  .add__act {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-4);
  }
</style>
