<!-- Copyright (c) 2026 Torviello. -->
<!-- The app: the frame, what the server last said, and the one place that acts
     on models. -->
<script lang="ts">
  import { onMount } from "svelte";

  import AppFrame from "@torviello/design/src/layout/AppFrame.svelte";
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import ConfirmDialog from "@torviello/design/src/ui/molecules/ConfirmDialog.svelte";
  import RequestStrip from "@torviello/design/src/ui/molecules/RequestStrip.svelte";
  import SearchDialog from "@torviello/design/src/ui/molecules/SearchDialog.svelte";

  import Activity from "./Activity.svelte";
  import { createApi, type ApiError, type Model, type RequestEntry, type Status } from "./api";
  import ApiScreen from "./Api.svelte";
  import type { Controls, ModelCall } from "./controls";
  import EngineFoot from "./EngineFoot.svelte";
  import { createHistory } from "./history";
  import Logs from "./Logs.svelte";
  import { firstOffer, isBusy, onDisk } from "./models";
  import Models from "./Models.svelte";
  import Playground, { type Entry, type Photo } from "./Playground.svelte";
  import { poll } from "./poll";
  import { address, parse, TABS } from "./route";
  import { searchItems } from "./search";
  import Settings from "./Settings.svelte";

  interface Props {
    /** Where Serve answers; empty for the server that sent the page. */
    base?: string;
    /** Milliseconds between questions; the contract's by default. */
    pace?: { busy: number; idle: number };
    /** The address of the sample photo. */
    sample?: string;
    /** The addresses of the usual names, for a model of one's own. */
    labels?: { imagenet: string; coco: string };
  }

  let { base = "", pace = { busy: 1000, idle: 5000 }, sample = "", labels = { imagenet: "", coco: "" } }: Props = $props();

  // one server for the life of the page
  // svelte-ignore state_referenced_locally
  const api = createApi(base);
  const history = createHistory<Photo, Entry>();
  const own = new Set<string>();

  let route = $state(parse(location.hash));
  let chosen = $state(parse(location.hash).model);
  let status = $state<Status | null>(null);
  let models = $state<Model[] | null>(null);
  let diskFree = $state<number | null>(null);
  let computerMemory = $state<number | null>(null);
  let availableMemory = $state<number | null>(null);
  /** When the Serve that answered last was started. */
  let started = $state<number | null>(null);
  /** The strip and the Activity screen keep what they show. */
  let paused = $state(false);
  /** Settings are typed and not saved. */
  let dirty = $state(false);
  /** Where the person wants to go from unsaved settings. */
  let leaving = $state("");
  let waited = $state(false);
  /** The last thing that happened to a model, said once. */
  let said = $state("");
  const before = new Map<string, { now: string; name: string }>();
  let requests = $state.raw<RequestEntry[]>([]);
  let kept = $state(0);
  let viewing = $state("");
  let searching = $state(false);
  let adding = $state(false);
  let unreachable = $state(false);
  let listError = $state("");
  const errors = $state<Record<string, string>>({});
  const pending = $state<Record<string, boolean>>({});
  let playground = $state<ReturnType<typeof Playground>>();

  const up = $derived(!unreachable && status?.engine.state === "running");
  const offer = $derived(models ? firstOffer(models) : null);
  const screens = $derived(TABS.map((t) => ({ ...t, href: address(t.id), current: route.tab === t.id })));
  const bars = $derived.by(() => {
    void kept;
    const usable = onDisk(models ?? []);
    return requests.map((r) => {
      const entry = history.get(r.request_id);
      return {
        id: r.request_id,
        name: models?.find((m) => m.id === r.model)?.name ?? r.model,
        ms: r.ms,
        error: r.error,
        own: own.has(r.request_id),
        openable: !!entry && usable.some((m) => m.id === entry.model),
      };
    });
  });
  /** This page's requests that can be brought back, whatever others sent since. */
  const mine = $derived.by(() => {
    void kept;
    const usable = onDisk(models ?? []);
    return history.list().flatMap(([id, entry]) => {
      const model = usable.find((m) => m.id === entry.model);
      const found = entry.answer.predictions[0]?.label ?? entry.answer.detections[0]?.label ?? "nothing found";
      return model ? [{ id, name: model.name, ms: entry.answer.ms, detail: `${entry.photo.file.name}, ${found}` }] : [];
    });
  });
  /** This page's requests, and whether each can be brought back. */
  const sentHere = $derived(new Map(bars.filter((b) => b.own).map((b) => [b.id, b.openable])));
  /** Goes there, and says whether the screen let it. */
  const go = (to: string): boolean => {
    location.hash = to;
    return !(dirty && route.tab === "settings");
  };
  const items = $derived(
    searchItems(models ?? [], {
      use(model) {
        if (!onDisk(models ?? []).includes(model)) return void (location.hash = address("models", model.id));
        choose(model.id);
        if (model.state === "ready" && up) void run(model.id, "load");
      },
      addPhoto() {
        if (go(address("playground", chosen))) playground?.add();
      },
      trySample() {
        if (go(address("playground", chosen))) void playground?.trySample();
      },
      addModel() {
        if (go(address("models"))) adding = true;
      },
    }),
  );

  /** First start: the model to load as soon as its download ends. */
  let wanted = "";
  let after: number | null = null;
  let poller: ReturnType<typeof poll> | undefined;

  async function askRequests(): Promise<void> {
    const got = await api.requests(after).catch(() => null);
    if (!got) return;
    after = got.next;
    if (got.requests.length) requests = [...requests, ...got.requests].slice(-200);
  }

  function announce(list: readonly Model[]): void {
    const words = list.flatMap((m) => {
      const step = m.state === "downloading" && m.size_bytes ? Math.floor(((m.downloaded_bytes ?? 0) / m.size_bytes) * 4) * 25 : "";
      const now = `${m.state} ${step}`;
      const was = before.get(m.id)?.now;
      before.set(m.id, { now, name: m.name });
      if (was === undefined || was === now) return [];
      const what = m.state === "downloading" ? `downloading, ${step || 0}%`
        : m.state === "loading" || m.state === "loaded" ? m.state
        : m.state === "failed" ? `failed: ${m.error ?? "no reason was given"}`
        : m.state === "ready" && !was.startsWith("loaded") && !was.startsWith("loading") ? "downloaded"
        : m.state === "absent" ? (was.startsWith("downloading") ? "download cancelled" : "deleted")
        : "";
      return [what && `${m.name}: ${what}`];
    });
    // a model of the person's own leaves the list when it is deleted
    for (const [id, gone] of before) {
      if (list.some((m) => m.id === id)) continue;
      before.delete(id);
      words.push(`${gone.name}: deleted`);
    }
    if (words.length) said = words.filter(Boolean).join(". ");
  }

  async function ask(): Promise<void> {
    const [health, list] = await Promise.allSettled([api.status(), api.models()]);
    // an answer that cannot be read is not the same as no answer
    const refused = health.status === "rejected" ? (health.reason as ApiError) : null;
    unreachable = !!refused && refused.status === null;
    if (health.status === "fulfilled") {
      status = health.value;
      // another Serve counts its requests afresh
      if (started !== null && status.serve_started_at !== started) {
        [after, requests] = [null, []];
        own.clear();
      }
      started = status.serve_started_at;
    }
    await askRequests();
    listError = list.status === "rejected" ? (list.reason as Error).message : refused?.message ?? "";
    if (list.status === "rejected") return;
    models = list.value.models;
    announce(models);
    diskFree = list.value.disk_free_bytes;
    computerMemory = list.value.computer_memory_bytes;
    availableMemory = list.value.available_memory_bytes;

    const first = firstOffer(models);
    if (first?.state === "downloading") wanted = first.id;
    if (wanted && models.some((m) => m.id === wanted && m.state === "ready")) {
      const id = wanted;
      wanted = "";
      if (route.tab === "playground") choose(id);
      void run(id, "load");
    }
  }

  async function run(id: string, call: ModelCall): Promise<void> {
    if (call === "download" && offer?.id === id) wanted = id;
    if (call === "cancelDownload" && wanted === id) wanted = "";
    pending[id] = true;
    errors[id] = "";
    try {
      await api[call](id);
    } catch (error) {
      errors[id] = (error as Error).message;
    }
    await poller?.now();
    pending[id] = false;
  }

  async function restart(): Promise<void> {
    try {
      await api.restartEngine();
    } catch (error) {
      listError = (error as Error).message;
    }
    await poller?.now();
  }

  const controls: Controls = {
    get up() {
      return up;
    },
    errors,
    pending,
    run: (id, call) => run(id, call),
  };

  function choose(model: string): void {
    chosen = model;
    location.hash = address("playground", model);
  }

  function answered(id: string | null, entry: Entry | null): void {
    if (id) own.add(id);
    if (id && entry) history.add(id, entry);
    kept++;
    void poller?.now();
  }

  function open(id: string): void {
    const entry = history.get(id);
    if (entry) playground?.recall(id, entry);
  }

  function onhashchange(): void {
    const next = parse(location.hash);
    if (dirty && route.tab === "settings" && next.tab !== "settings") {
      // the screen stays until the person has said
      leaving = location.hash;
      window.history.replaceState(null, "", address("settings"));
      return;
    }
    route = next;
    if (route.tab === "playground" && route.model) chosen = route.model;
  }

  function leave(): void {
    const to = leaving;
    dirty = false;
    leaving = "";
    location.hash = to;
  }

  function onkeydown(event: KeyboardEvent): void {
    if (!(event.metaKey || event.ctrlKey) || event.key.toLowerCase() !== "k") return;
    event.preventDefault();
    searching = true;
  }

  $effect(() => {
    document.title = `${TABS.find((t) => t.id === route.tab)!.label} · Torviello Serve`;
  });

  onMount(() => {
    // a sign of waiting only when the wait is long enough to be one
    const timer = setTimeout(() => (waited = true), 300);
    poller = poll(ask, () => (models && isBusy(models) ? pace.busy : pace.idle));
    return () => {
      clearTimeout(timer);
      poller?.stop();
    };
  });
</script>

<svelte:window {onhashchange} {onkeydown} onbeforeunload={(e) => dirty && e.preventDefault()} />

{#snippet foot()}
  <EngineFoot engine={status?.engine ?? null} {unreachable} {waited} />
{/snippet}

{#snippet notice()}
  {#if unreachable}
    <p data-next>Torviello Serve is not answering. Start it again; this page reconnects by itself.</p>
  {:else if status && status.engine.state !== "running"}
    <p data-next>
      {#if status.engine.state === "stopped"}The engine is stopped. {status.engine.reason ?? ""}
      {:else if status.engine.state === "starting"}The engine is starting.
      {:else}The engine stopped and is starting again.{/if}
    </p>
    {#if status.engine.state === "stopped"}
      <Button label="Start the engine again" variant="quiet" size="compact" onclick={restart} />
    {/if}
  {:else if listError}
    <p data-next>{listError}</p>
  {/if}
{/snippet}

{#snippet strip()}
  <RequestStrip requests={bars} kept={mine} current={viewing} onopen={open} bind:paused
    empty={onDisk(models ?? []).length ? "Add a photo and its request shows here." : "No requests yet."} />
{/snippet}

<AppFrame name="Serve" {screens} {foot} {notice} {strip}>
  <div class="slot" hidden={route.tab !== "playground"}>
    <Playground bind:this={playground} {api} {models} {controls} {chosen} {sample} active={route.tab === "playground"}
      origin={base || location.origin} onchoose={choose} onsearch={() => (searching = true)} onphoto={history.show}
      onrequest={answered} onview={(id) => (viewing = id)} />
  </div>
  {#if route.tab === "models"}
    <Models {api} {models} {controls} {diskFree} {computerMemory} {availableMemory} {waited} engineMemory={status?.engine.memory_bytes ?? null}
      {labels} wanted={route.model} bind:adding onsearch={() => (searching = true)} onadded={async () => void (await poller?.now())} />
  {:else if route.tab === "activity"}
    <Activity {api} {models} model={route.model} {requests} own={sentHere} bind:paused every={pace.idle} onopen={open}
      onsearch={() => (searching = true)} />
  {:else if route.tab === "logs"}
    <Logs {api} {models} {started} every={pace.busy} onsearch={() => (searching = true)} />
  {:else if route.tab === "api"}
    <ApiScreen {status} {models} onsearch={() => (searching = true)} />
  {:else if route.tab === "settings"}
    <Settings {api} {models} every={pace.idle} bind:dirty onrestart={restart} onsearch={() => (searching = true)} />
  {/if}
</AppFrame>

<p class="sr" role="status" data-announce>{said}</p>

<SearchDialog bind:open={searching} {items} />

<ConfirmDialog open={!!leaving} title="Leave without saving?" text="What you typed in Settings is not saved and will be lost."
  stay="Stay here" leave="Leave without saving" onstay={() => (leaving = "")} onleave={leave} />

<style>
  .slot {
    height: 100%;
  }

  .sr {
    position: fixed;
    top: 0;
    width: 1px;
    height: 1px;
    margin: 0;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
