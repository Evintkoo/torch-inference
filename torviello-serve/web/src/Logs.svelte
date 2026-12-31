<!-- Copyright (c) 2026 Torviello. -->
<!-- The engine's log as it is written, by level and model. Never the content of
     a request. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";

  import AppScreen from "@torviello/design/src/layout/AppScreen.svelte";
  import Waiting from "@torviello/design/src/ui/atoms/Waiting.svelte";
  import LogList from "@torviello/design/src/ui/molecules/LogList.svelte";
  import SelectField from "@torviello/design/src/ui/molecules/SelectField.svelte";

  import { readFailure, type Api, type Level, type LogLine, type Model } from "./api";
  import { poll } from "./poll";
  import SearchButton from "./SearchButton.svelte";

  interface Props {
    api: Api;
    models: readonly Model[] | null;
    /** When this Serve started: another one counts its lines afresh. */
    started: number | null;
    /** Milliseconds between questions. */
    every: number;
    onsearch: () => void;
  }

  let { api, models, started, every, onsearch }: Props = $props();

  /** The most lines the page holds. */
  const KEPT = 5000;
  const LEVELS = [
    { value: "error", label: "Errors only" },
    { value: "warn", label: "Warnings and errors" },
    { value: "info", label: "Info and worse" },
    { value: "debug", label: "Everything" },
  ];

  let level = $state<Level>("info");
  let model = $state("");
  let got = $state.raw<{ of: string; lines: LogLine[]; next: number | null } | null>(null);
  let failed = $state("");
  let poller: ReturnType<typeof poll> | undefined;

  const of = $derived(`${started} ${level} ${model}`);
  const lines = $derived(got?.of === of ? got.lines : null);
  const choices = $derived([{ value: "", label: "All models" }, ...(models ?? []).map((m) => ({ value: m.id, label: m.name }))]);
  const empty = $derived(
    level === "debug" && !model ? "The engine has written no line yet." : "No line matches. Choose a level with more in it, or all models.",
  );

  async function ask(): Promise<void> {
    const mine = of;
    const held = got?.of === mine ? got : null;
    try {
      const answer = await api.logs(held?.next ?? null, level, model);
      failed = "";
      if (mine !== of || (held && !answer.lines.length)) return;
      got = { of: mine, lines: [...(held?.lines ?? []), ...answer.lines].slice(-KEPT), next: answer.next };
    } catch (error) {
      failed = readFailure(error);
    }
  }

  $effect(() => {
    void of;
    untrack(() => void poller?.now());
  });

  onMount(() => {
    poller = poll(ask, () => every);
    return () => poller?.stop();
  });
</script>

{#snippet bar()}
  <h1>Logs</h1>
  <SelectField id="log-level" label="Level" compact options={LEVELS} value={level} onchange={(v) => (level = v as Level)} />
  <SelectField id="log-model" label="Model" compact options={choices} value={model} onchange={(v) => (model = v)} />
  <span class="space"></span>
  <SearchButton onclick={onsearch} />
{/snippet}

<AppScreen label="Logs" {bar}>
  <div class="logs">
    <p class="why" role="alert">{failed}</p>
    <div class="list">
      {#if lines}
        <!-- a fresh list for another choice, which follows again -->
        {#key of}<LogList label="Log lines, the newest last" {lines} {empty} />{/key}
      {:else if !failed}
        <div class="wait"><Waiting label="Fetching the log…" /></div>
      {/if}
    </div>
  </div>
</AppScreen>

<style>
  h1 {
    margin: 0;
    font-size: var(--tv-size-base);
  }

  .space {
    margin-left: auto;
  }

  .logs {
    display: flex;
    flex-direction: column;
    height: 100%;
  }

  .list {
    flex: 1;
    min-height: 0;
  }

  .why {
    margin: 0;
    padding: var(--tv-space-2) var(--tv-space-4);
    color: var(--tv-accent-orange-light);
    overflow-wrap: anywhere;
  }

  .why:empty {
    display: none;
  }

  .wait {
    padding: var(--tv-space-4);
  }

  @media (max-width: 820px) {
    /* the screen scrolls as a whole here, so the list has a height of its own */
    .logs {
      height: 68dvh;
    }
  }
</style>
