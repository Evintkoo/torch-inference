<!-- Copyright (c) 2026 Torviello. -->
<!-- The request on view as code, ready to copy. -->
<script lang="ts">
  import TextButton from "@torviello/design/src/ui/atoms/TextButton.svelte";
  import ViewTabs from "@torviello/design/src/ui/molecules/ViewTabs.svelte";
  import { copy } from "@torviello/design/src/lib/copy";

  import type { Task } from "./api";
  import { codeFor, LANGUAGES, type Language } from "./calls";

  interface Props {
    task: Task;
    model: string;
    file: string;
    origin: string;
    /** Keeps the tabs' ids apart where the page holds more than one block. */
    scope?: string;
    /** Says what the block is; off where a heading above already does. */
    headed?: boolean;
  }

  let { task, model, file, origin, scope = "", headed = true }: Props = $props();

  let language = $state<Language>("curl");
  const code = $derived(codeFor(language, task, model, file, origin));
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
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<pre class="tv-mono tv-size-xs" id="view-panel-{scope}{language}" role="tabpanel" aria-labelledby="view-tab-{scope}{language}" tabindex="0"><code>{code}</code></pre>
<p class="tv-type-muted" role="status">{copied.code === code ? copied.words : ""}</p>
<p class="tv-type-muted">Run it in the folder that holds {file}.</p>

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
