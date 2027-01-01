<!-- Copyright (c) 2026 Torviello. -->
<!-- The request on view as code, ready to copy. -->
<script lang="ts">
  import TextButton from "@torviello/design/src/ui/atoms/TextButton.svelte";
  import ViewTabs from "@torviello/design/src/ui/molecules/ViewTabs.svelte";
  import { copy } from "@torviello/design/src/lib/copy";

  import type { Task } from "./api";
  import { codeFor, LANGUAGES, SAMPLE, type Language } from "./calls";

  interface Props {
    task: Task;
    model: string;
    /** The person's photo; null where there is none, and the sample stands in. */
    file: string | null;
    /** The address of the sample photo, or "". */
    sample: string;
    origin: string;
    /** Keeps the tabs' ids apart where the page holds more than one block. */
    scope?: string;
    /** Says what the block is; off where a heading above already does. */
    headed?: boolean;
  }

  let { task, model, file, sample, origin, scope = "", headed = true }: Props = $props();

  let language = $state<Language>("curl");
  const from = $derived(file === null && sample ? new URL(sample, location.href).href : "");
  const name = $derived(file ?? (sample ? SAMPLE : "photo.jpg"));
  const code = $derived(codeFor(language, task, model, name, origin, from));
  let copied = $state({ code: "", words: "" });

  async function take(): Promise<void> {
    const of = code;
    copied = { code: of, words: await copy(of, "Copied", "Select the code and copy it.") };
  }
</script>

<div class="top">
  {#if headed}<h2 class="tv-semibold">Call it from your code</h2>{/if}
  <TextButton tone="plain" onclick={take}>Copy</TextButton>
</div>
<ViewTabs quiet label="Language" views={LANGUAGES.map((l) => ({ id: scope + l.id, label: l.label }))} active={scope + language}
  onselect={(id) => (language = id.slice(scope.length) as Language)} />
<p class="tv-type-muted">
  {#if from && language === "curl"}
    It saves a sample photo in the folder you are in, then sends it. To send your own, run only the second command with your photo's name.
  {:else}
    Run it in the folder that holds {name}.
    {#if from}<a class="tv-text-link" href={from} download={SAMPLE}>Save the sample photo</a>{/if}
  {/if}
</p>
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<pre class="tv-mono tv-size-xs" id="view-panel-{scope}{language}" role="tabpanel" aria-labelledby="view-tab-{scope}{language}" tabindex="0"><code>{code}</code></pre>
<p class="tv-type-muted" role="status">{copied.code === code ? copied.words : ""}</p>

<style>
  .top {
    display: flex;
    justify-content: flex-end;
    align-items: center;
  }

  h2,
  p {
    margin: 0;
    font-size: var(--tv-size-sm);
    overflow-wrap: anywhere;
  }

  /* after the rule above, whose margin would undo it */
  h2 {
    margin-right: auto;
  }

  p:empty {
    display: none;
  }

  pre {
    margin: 0;
    padding: var(--tv-space-3);
    border-radius: var(--tv-radius-control);
    background: var(--tv-surface-card);
    overflow-x: auto;
    white-space: pre;
  }

  code {
    font: inherit;
  }
</style>
