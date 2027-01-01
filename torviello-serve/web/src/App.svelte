<!-- Copyright (c) 2026 Torviello. -->
<!-- The app: the frame, what the server last said, and the one place that acts
     on models. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";

  import AppFrame from "@torviello/design/src/layout/AppFrame.svelte";
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import ConfirmDialog from "@torviello/design/src/ui/molecules/ConfirmDialog.svelte";
  import RequestStrip from "@torviello/design/src/ui/molecules/RequestStrip.svelte";
  import SearchDialog from "@torviello/design/src/ui/molecules/SearchDialog.svelte";

  import Activity from "./Activity.svelte";
  import { createApi, Lost, readFailure, UNSURE, type ApiError, type Model, type RequestEntry, type Status } from "./api";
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
    /** Milliseconds an answer may take before the page says so. */
    patience?: number;
  }

  let { base = "", pace = { busy: 1000, idle: 5000 }, sample = "", labels = { imagenet: "", coco: "" }, patience = 30_000 }: Props = $props();

  // one server for the life of the page
  // svelte-ignore state_referenced_locally
  const api = createApi(base, patience);
  const history = createHistory<Photo, Entry>();
  const own = new Set<string>();
  /** The calls on models that are on their way, by model and call. */
  const sending = new Set<string>();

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
  /** The steps through the history the person wants to take from unsaved settings. */
  let leaving = $state(0);
  let waited = $state(false);
  /** The last thing that happened to a model, said once. */
  let said = $state("");
  const before = new Map<string, { now: string; name: string }>();
  /** Null until Serve has listed them. */
  let requests = $state.raw<RequestEntry[] | null>(null);
  let requestsError = $state("");
  let kept = $state(0);
  let viewing = $state("");
  let searching = $state(false);
  let adding = $state(false);
  let unreachable = $state(false);
  let listError = $state("");
  /** The engine's state at the last answer, whether it was ever seen running,
      and what is said for a while once it runs. */
  let engineWas = "running";
  let ran = false;
  let good = $state("");
  let forgetting: ReturnType<typeof setTimeout> | undefined;
  /** How often the engine's state or reason has changed, as far as was seen. */
  let turns = $state(0);
  let reasonWas: string | null = null;
  /** Why the restart asked for in the notice failed, and at which turn it was asked. */
  let failedRestart = $state.raw<{ why: string; at: number } | null>(null);
  /** The person pressed the notice's button: the focus reads what follows. */
  let pressed = $state(false);
  let restarting = $state(false);
  const errors = $state<Record<string, string>>({});
  const pending = $state<Record<string, boolean>>({});
  const slow = $state<Record<string, boolean>>({});
  const waits = new Map<string, AbortController>();
  /** The models whose call was lost: since which question, and in which state. */
  const gone = new Map<string, { since: number; was: Model["state"] | undefined }>();
  let asked = 0;
  let heard = $state(0);
  let playground = $state<ReturnType<typeof Playground>>();

  const up = $derived(!unreachable && status?.engine.state === "running");
  // one line that changes its words, so that the focus on it stays
  const trouble = $derived.by(() => {
    if (unreachable) return "Torviello Serve is not answering. Start it again; this page reconnects by itself.";
    const engine = status?.engine;
    // an answer is about the engine as it was at the press: what came since wins
    if (failedRestart?.at === turns && engine?.state === "stopped") return failedRestart.why;
    if (engine?.state === "stopped") return `The engine is stopped. ${engine.reason ?? ""}`;
    if (engine?.state === "starting") return "The engine is starting.";
    if (engine?.state === "restarting") return "The engine stopped and is starting again.";
    return listError || good;
  });

  // The notice is not a live region of its own, so that what the focus reads is
  // not read twice: what a press starts is left to the focus, the rest is said.
  let lastTrouble = "";
  $effect(() => {
    const words = trouble;
    untrack(() => {
      const state = status?.engine.state;
      const read = pressed && !unreachable && (state === "starting" || state === "restarting");
      if (lastTrouble && said === lastTrouble) said = "";
      lastTrouble = words;
      if (words && !read) said = words;
    });
  });
  const offer = $derived(models ? firstOffer(models) : null);
  const screens = $derived(TABS.map((t) => ({ ...t, href: address(t.id), current: route.tab === t.id })));
  const bars = $derived.by(() => {
    void kept;
    const usable = onDisk(models ?? []);
    // A request is keyed by its id only where this page sent it, and only once:
    // Serve has none for one it refused, and a program may send one id twice.
    const keyed = new Set<string>();
    return (requests ?? []).map((r) => {
      const sent = r.request_id ?? "";
      const entry = history.get(sent);
      const first = (own.has(sent) || !!entry) && !keyed.has(sent);
      if (first) keyed.add(sent);
      const openable = first && !!entry && usable.some((m) => m.id === entry.model);
      return {
        id: first ? sent : `#${r.seq}`,
        name: models?.find((m) => m.id === r.model)?.name ?? r.model ?? "Model not known",
        ms: r.ms,
        error: r.error,
        own: own.has(sent),
        openable,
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
    try {
      const got = await api.requests(after);
      after = got.next;
      requestsError = "";
      if (!requests || got.requests.length) requests = [...(requests ?? []), ...got.requests].slice(-200);
    } catch (error) {
      requestsError = readFailure(error);
    }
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
    const question = ++asked;
    const [health, list] = await Promise.allSettled([api.status(), api.models()]);
    // an answer that cannot be read is not the same as no answer
    const refused = health.status === "rejected" ? (health.reason as ApiError) : null;
    unreachable = !!refused && refused.status === null;
    if (health.status === "fulfilled") {
      heard = question;
      // Serve has answered since: that it is gone is no longer what there is to say
      for (const [id, { since }] of gone) if (question > since) errors[id] = UNSURE;
      status = health.value;
      // another Serve counts its requests afresh
      if (started !== null && status.serve_started_at !== started) {
        [after, requests] = [null, null];
        own.clear();
      }
      started = status.serve_started_at;
      const now = status.engine.state;
      if (now === "running") {
        if (engineWas !== "running") welcome(ran ? "The engine is running again." : "The engine is running.");
        ran = true;
      } else {
        good = "";
        // later trouble is nobody's press
        if (engineWas === "running") pressed = false;
      }
      if (now !== engineWas || status.engine.reason !== reasonWas) turns++;
      reasonWas = status.engine.reason;
      engineWas = now;
    }
    // asked beside the models, which must not wait for it
    const listed = askRequests();
    listError = list.status === "rejected" ? (list.reason as Error).message : refused?.message ?? "";
    if (list.status === "rejected") return listed;
    models = list.value.models;
    // a model that has moved on says itself what became of the call
    for (const [id, { since, was }] of gone) {
      if (question <= since || models.find((m) => m.id === id)?.state === was) continue;
      errors[id] = "";
      gone.delete(id);
    }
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
    await listed;
  }

  /** Good news goes after a while, but not from under the focus. */
  function welcome(words: string): void {
    good = words;
    clearTimeout(forgetting);
    const forget = () => {
      if (document.activeElement?.closest(".tv-app__notice")) forgetting = setTimeout(forget, 1000);
      else good = "";
    };
    forgetting = setTimeout(forget, Math.max(2 * pace.idle, 2000));
  }

  async function run(id: string, call: ModelCall): Promise<void> {
    // the same call is not sent twice, however it is asked for; another one may
    // follow, as the load that ends a first download does
    const same = `${id} ${call}`;
    if (sending.has(same)) return;
    sending.add(same);
    if (call === "download" && offer?.id === id) wanted = id;
    if (call === "cancelDownload" && wanted === id) wanted = "";
    pending[id] = true;
    errors[id] = "";
    gone.delete(id);
    const was = models?.find((m) => m.id === id)?.state;
    const wait = new AbortController();
    waits.set(id, wait);
    const timer = setTimeout(() => (slow[id] = true), patience);
    try {
      // the engine takes a damaged file for an installed one, and would fetch nothing
      if (call === "download" && models?.find((m) => m.id === id)?.failure === "file") await api.remove(id, wait.signal);
      await api[call](id, wait.signal);
    } catch (error) {
      const why = (error as Error).message;
      // of a load only: a picture for a model that is not loaded gets the same words
      errors[id] = call === "load" && why === "model asset is not ready" ? "The model was not loaded: its file is missing or not whole." : why;
      if (error instanceof Lost) gone.set(id, { since: asked, was });
    }
    clearTimeout(timer);
    slow[id] = false;
    await poller?.now();
    pending[id] = false;
    sending.delete(same);
  }

  /** Gives why this call was refused or left unanswered, or "". What the
      notice shows of a restart asked for there is a matter of its own. */
  async function restart(inNotice = false): Promise<string> {
    if (restarting) return "";
    restarting = true;
    failedRestart = null;
    const at = turns;
    let why = "";
    try {
      await api.restartEngine();
    } catch (error) {
      // the notice says that Serve is gone only for as long as it is so
      const lost = error instanceof Lost;
      why = lost ? "The connection to Serve was lost, so it is not known whether the engine is restarting." : (error as Error).message;
      if (inNotice && !lost) failedRestart = { why, at };
    }
    await poller?.now();
    restarting = false;
    return why;
  }

  const controls: Controls = {
    get up() {
      return up;
    },
    errors,
    pending,
    slow,
    stop: (id) => waits.get(id)?.abort(),
    asked: () => asked,
    get answered() {
      return heard;
    },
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

  /** Each entry of the history is numbered, so that a step can be taken back. */
  let entry: number = window.history.state?.entry ?? 0;
  window.history.replaceState({ entry }, "");

  function onhashchange(): void {
    const next = parse(location.hash);
    let now: number | undefined = window.history.state?.entry;
    // an entry not seen before was made by a link
    if (now === undefined) window.history.replaceState({ entry: (now = entry + 1) }, "");
    if (dirty && route.tab === "settings" && next.tab !== "settings") {
      // the screen stays, and the history as it was, until the person has said
      leaving = now - entry;
      window.history.go(-leaving);
      return;
    }
    entry = now;
    // leaving Activity, or choosing another model on it, ends its pause
    if ((route.tab === "activity" || next.tab === "activity") && (route.tab !== next.tab || route.model !== next.model)) paused = false;
    route = next;
    if (route.tab === "playground" && route.model) chosen = route.model;
  }

  function leave(): void {
    const steps = leaving;
    dirty = false;
    leaving = 0;
    window.history.go(steps);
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
  <EngineFoot engine={status?.engine ?? null} {models} {unreachable} {waited} />
{/snippet}

{#snippet notice()}
  {#if trouble}<p data-next>{trouble}</p>{/if}
  {#if !unreachable && status?.engine.state === "stopped"}
    <Button label="Start the engine again" variant="quiet" size="compact" disabled={restarting}
      onclick={() => ((pressed = true), restart(true))} />
  {/if}
{/snippet}

{#snippet strip()}
  <RequestStrip requests={bars} kept={mine} current={viewing} onopen={open} bind:paused pausable={route.tab !== "activity"}
    empty={requestsError ? "The requests cannot be listed."
      : !requests ? "" : onDisk(models ?? []).length ? "Add a photo and its request shows here." : "No requests yet."} />
{/snippet}

<AppFrame name="Serve" {screens} {foot} {notice} {strip}>
  <div class="slot" hidden={route.tab !== "playground"}>
    <Playground bind:this={playground} {api} {models} {controls} {chosen} {sample} active={route.tab === "playground"}
      origin={base || location.origin} engineDevice={status?.engine.device ?? null} onchoose={choose} onsearch={() => (searching = true)} onphoto={history.show}
      onrequest={answered} onview={(id) => (viewing = id)} />
  </div>
  {#if route.tab === "models"}
    <Models {api} {models} {controls} {diskFree} {computerMemory} {availableMemory} {waited} engineMemory={status?.engine.memory_bytes ?? null} engineDevice={status?.engine.device ?? null}
      {labels} wanted={route.model} bind:adding onsearch={() => (searching = true)} onadded={async () => void (await poller?.now())} />
  {:else if route.tab === "activity"}
    <Activity {api} {models} model={route.model} {requests} {requestsError} own={sentHere} bind:paused every={pace.idle} onopen={open}
      onsearch={() => (searching = true)} />
  {:else if route.tab === "logs"}
    <Logs {api} {models} {started} every={pace.busy} onsearch={() => (searching = true)} />
  {:else if route.tab === "api"}
    <ApiScreen {status} {models} {controls} {sample} onsearch={() => (searching = true)} />
  {:else if route.tab === "settings"}
    <Settings {api} {models} every={pace.idle} bind:dirty onrestart={() => restart()}
      starting={restarting || status?.engine.state === "starting" || status?.engine.state === "restarting"} onsearch={() => (searching = true)} />
  {/if}
</AppFrame>

<p class="sr" role="status" data-announce>{said}</p>

<SearchDialog bind:open={searching} {items} />

<ConfirmDialog open={leaving !== 0} title="Leave without saving?" text="What you typed in Settings is not saved and will be lost."
  stay="Stay here" leave="Leave without saving" onstay={() => (leaving = 0)} onleave={leave} />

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
