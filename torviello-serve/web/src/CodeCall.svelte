<!-- Copyright (c) 2026 Torviello. -->
<!-- The request on view as code, ready to copy. -->
<script lang="ts">
  import TextButton from "@torviello/design/src/ui/atoms/TextButton.svelte";
  import ViewTabs from "@torviello/design/src/ui/molecules/ViewTabs.svelte";

  import type { Task } from "./api";
  import { codeFor, LANGUAGES, type Language } from "./calls";

  let { task, model, file, origin }: { task: Task; model: string; file: string; origin: string } = $props();

  let language = $state<Language>("curl");
  const code = $derived(codeFor(language, task, model, file, origin));
  let copied = $state({ code: "", words: "" });

  async function copy(): Promise<void> {
    try {
      await navigator.clipboard.writeText(code);
      copied = { code, words: "Copied" };
    } catch {
      copied = { code, words: "Select the code and copy it." };
    }
  }
</script>

<div class="top">
  <h2 class="tv-semibold">Call it from your code</h2>
  <TextButton tone="plain" onclick={copy}>Copy</TextButton>
</div>
<ViewTabs quiet label="Language" views={LANGUAGES} active={language} onselect={(id) => (language = id as Language)} />
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<pre class="tv-mono tv-size-xs" id="view-panel-{language}" role="tabpanel" aria-labelledby="view-tab-{language}" tabindex="0"><code>{code}</code></pre>
<p class="tv-type-muted" role="status">{copied.code === code ? copied.words : ""}</p>
<p class="tv-type-muted">Run it in the folder that holds {file}.</p>

<style>
  .top {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }

  h2,
  p {
    margin: 0;
    font-size: var(--tv-size-sm);
    overflow-wrap: anywhere;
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
