<!-- Copyright (c) 2026 Torviello. -->
<!-- The last hour: what was asked, how long it took, what failed, and the
     latest requests one by one. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";

  import AppScreen from "@torviello/design/src/layout/AppScreen.svelte";
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import Waiting from "@torviello/design/src/ui/atoms/Waiting.svelte";
  import DataTable from "@torviello/design/src/ui/molecules/DataTable.svelte";
  import LineChart from "@torviello/design/src/ui/molecules/LineChart.svelte";
  import SelectField from "@torviello/design/src/ui/molecules/SelectField.svelte";
  import { clock, shortClock } from "@torviello/design/src/lib/clock";

  import { AWAY, readFailure, type Activity, type ActivityPoint, type Api, type Model, type RequestEntry } from "./api";
  import { MEMORY_MB, ms } from "./format";
  import { poll } from "./poll";
  import { address } from "./route";
  import SearchButton from "./SearchButton.svelte";

  interface Props {
    api: Api;
    models: readonly Model[] | null;
    /** The model named by the address; "" is all of them. */
    model: string;
    /** The latest requests Serve answered, oldest first; null until listed. */
    requests: readonly RequestEntry[] | null;
    /** Why they could not be listed, or "". */
    requestsError: string;
    /** This page's requests, and whether each can be brought back. */
    own: ReadonlyMap<string, boolean>;
    paused: boolean;
    /** Milliseconds between questions. */
    every: number;
    onopen: (id: string) => void;
    onsearch: () => void;
  }

  let { api, models, model, requests, requestsError, own, paused = $bindable(), every, onopen, onsearch }: Props = $props();

  let got = $state.raw<{ model: string; data: Activity } | null>(null);
  let failed = $state("");
  /** The requests as they were when the screen was paused. */
  let held = $state.raw<{ requests: readonly RequestEntry[] | null; error: string } | null>(null);
  let poller: ReturnType<typeof poll> | undefined;

  const data = $derived(got?.model === model ? got.data : null);
  // Serve lists every model whichever one the points are narrowed to
  const listedModels = $derived((data?.models ?? []).filter((m) => !model || m.id === model));
  const listed = $derived(held ? held.requests : requests);
  const listError = $derived(held ? held.error : requestsError);
  // the same words for the charts and the list are said once, above
  const repeated = $derived(listError === AWAY && failed === AWAY);
  const list = $derived((listed ?? []).filter((r) => !model || r.model === model).toReversed());
  const nameOf = (id: string) => models?.find((m) => m.id === id)?.name ?? id;
  const askedOf = (id: string | null) => (id === null ? "Model not known" : nameOf(id));
  // every model that is here or was asked in the hour
  const choices = $derived.by(() => {
    const ids = new Set([...(models ?? []).map((m) => m.id), ...(data?.models.map((m) => m.id) ?? []), ...(model ? [model] : [])]);
    return [{ value: "", label: "All models" }, ...[...ids].map((id) => ({ value: id, label: nameOf(id) }))];
  });
  /** Serve answers null for the time before it started. */
  const span = $derived(data?.points.some((p) => p.rps === null) ? "since Torviello Serve started" : "in this hour");
  /** It is known that nothing was asked in that time: unknown is not zero. */
  const quiet = $derived(
    !!data && !listedModels.some((m) => m.requests) && !data.points.some((p) => p.rps) &&
      (listedModels.length > 0 || data.points.some((p) => p.rps === 0)),
  );

  const series = (key: keyof ActivityPoint, scale = 1) =>
    (data?.points ?? []).map((p) => {
      const value = p[key];
      return { at: p.at, value: value === null ? null : Math.round((value / scale) * 100) / 100 };
    });
  const CHARTS: [string, string, keyof ActivityPoint, number][] = [
    ["Requests per second", "req/s", "rps", 1],
    ["Errors", "", "errors", 1],
    ["Middle latency: half were faster", "ms", "p50_ms", 1],
    ["Slowest 1% latency: 99 in 100 were faster", "ms", "p99_ms", 1],
    ["Memory used by the engine", "MB", "memory_bytes", MEMORY_MB],
    ["Requests being answered at once", "", "queue", 1],
  ];

  const took = (value: number | null) => (value === null ? "not known" : ms(value));
  const modelRows = $derived(
    listedModels.map((m) => ({ id: m.id, name: nameOf(m.id), requests: m.requests, errors: m.errors, p50: took(m.p50_ms), p99: took(m.p99_ms) })),
  );
  const requestRows = $derived(list.map((r) => ({ id: r.seq, request: r })));

  async function ask(): Promise<void> {
    if (paused) return;
    const of = model;
    try {
      const answer = await api.activity(of);
      // paused while it was on its way: what is shown stays
      if (paused) return;
      if (of === model) [got, failed] = [{ model: of, data: answer }, ""];
    } catch (error) {
      if (!paused) failed = readFailure(error);
    }
  }

  // what is shown is taken once, as the pause begins, "not yet listed" included
  $effect.pre(() => {
    if (!paused) held = null;
    else untrack(() => (held ??= { requests, error: requestsError }));
  });

  $effect(() => {
    void model;
    void paused;
    untrack(() => void poller?.now());
  });

  onMount(() => {
    poller = poll(ask, () => every);
    return () => poller?.stop();
  });
</script>

{#snippet bar()}
  <h1>Activity</h1>
  <SelectField id="activity-model" label="Model" compact options={choices} value={model}
    onchange={(id) => (location.hash = address("activity", id))} />
  <span class="tv-screen__space"></span>
  <SearchButton onclick={onsearch} />
  <span class="pause"><Button label={paused ? "Continue" : "Pause"} variant="quiet" size="compact" onclick={() => (paused = !paused)} /></span>
{/snippet}

{#snippet requestCell(row: Record<string, unknown>, column: { key: string })}
  {@const request = row.request as RequestEntry}
  {#if column.key === "at"}
    <span class="tv-mono">{clock(request.at)}</span>
  {:else if column.key === "model"}
    {askedOf(request.model)}
  {:else if column.key === "took"}
    <span class="tv-mono">{took(request.ms)}</span>
  {:else if column.key === "result"}
    {#if request.error === null}<span class="tv-type-muted">Answered</span>{:else}<span class="tv-alert">Failed: {request.error}</span>{/if}
  {:else if request.request_id !== null && own.get(request.request_id)}
    <Button label="Open" variant="quiet" size="compact" onclick={() => onopen(request.request_id!)} />
  {:else}
    <span class="tv-type-muted">{request.request_id !== null && own.has(request.request_id) ? "This page, photo not kept" : "Another program"}</span>
  {/if}
{/snippet}

<AppScreen label="Activity" {bar}>
  <div class="activity">
    <p class="tv-alert" role="alert">{failed}</p>
    {#if data}
      <p class="tv-type-muted" data-next>
        {paused ? "Paused: nothing here changes until you continue." : "The last hour, brought up to date by itself."}
        {quiet ? `No requests ${model ? `to ${nameOf(model)} ` : ""}${span}. Send one from the Playground, or with a call from the API screen.` : ""}
      </p>
      <div class="charts">
        {#each CHARTS as [title, unit, key, scale] (key)}
          <LineChart {title} {unit} points={series(key, scale)} height={96} zero clock={shortClock} />
        {/each}
      </div>
      <DataTable caption="Each model, in this hour" rowKey="id" rows={modelRows} empty={!quiet ? "Not known for this hour." : model ? `${nameOf(model)} was not asked ${span}.` : `No model was asked ${span}.`}
        columns={[
          { key: "name", label: "Model" },
          { key: "requests", label: "Requests", numeric: true },
          { key: "errors", label: "Errors", numeric: true },
          { key: "p50", label: "Middle latency", numeric: true },
          { key: "p99", label: "Slowest 1%", numeric: true },
        ]} />
    {:else if !failed}
      {#if paused}
        <p class="tv-type-muted">Paused before the last hour was loaded. Continue to load it.</p>
      {:else}
        <Waiting label="Fetching the last hour…" />
      {/if}
    {/if}
    <div class="latest">
      <!-- the table's caption is the heading; without a table it is written here -->
      {#if !requestRows.length && (listed === null || listError) && !repeated}
        <h2 class="tv-size-md tv-semibold">Latest requests</h2>
      {/if}
      {#if listed === null && !listError}
        {#if paused}
          <p class="tv-type-muted">Paused before the latest requests were loaded.</p>
        {:else}
          <Waiting label="Fetching the latest requests…" />
        {/if}
      {:else if requestRows.length || !listError}
        <DataTable caption="Latest requests" rowKey="id" rows={requestRows} cell={requestCell} empty="No requests to list."
          columns={[
            { key: "at", label: "Time" },
            { key: "model", label: "Model" },
            { key: "took", label: "Took", numeric: true },
            { key: "result", label: "Result" },
            { key: "open", label: "Sent by" },
          ]} />
      {/if}
      <p class="tv-alert" role="alert">{repeated ? "" : listError}</p>
    </div>
  </div>
</AppScreen>

<style>
  .pause {
    display: grid;
    min-width: 6.5rem;
  }

  .activity {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-6);
    padding: var(--tv-space-4);
  }

  h2,
  p {
    margin: 0;
  }

  .latest {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-3);
  }

  .charts {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(min(100%, 20rem), 1fr));
    gap: var(--tv-space-6);
  }
</style>
