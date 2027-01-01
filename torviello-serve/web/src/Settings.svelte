<!-- Copyright (c) 2026 Torviello. -->
<!-- Serve's settings, what each changes, and what starts only after a restart. -->
<script lang="ts">
  import { onMount, tick } from "svelte";

  import AppScreen from "@torviello/design/src/layout/AppScreen.svelte";
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import Waiting from "@torviello/design/src/ui/atoms/Waiting.svelte";
  import SwitchField from "@torviello/design/src/ui/molecules/SwitchField.svelte";
  import TextField from "@torviello/design/src/ui/molecules/TextField.svelte";

  import { ApiError, Lost, readFailure, Unanswered, type Api, type Model, type SettingName, type Settings, type SettingsAnswer } from "./api";
  import { poll } from "./poll";
  import SearchButton from "./SearchButton.svelte";
  import { addressOf, differs, FIELDS, labelOf } from "./settings";

  interface Props {
    api: Api;
    models: readonly Model[] | null;
    /** Milliseconds between questions. */
    every: number;
    /** Something is typed that is not saved. */
    dirty?: boolean;
    /** A restart is under way, or the engine on its way up. */
    starting: boolean;
    /** Gives why the restart failed, or "". */
    onrestart: () => Promise<string>;
    onsearch: () => void;
  }

  let { api, models, every, dirty = $bindable(false), starting, onrestart, onsearch }: Props = $props();

  /** An emptied number field holds null until something is typed. */
  type Draft = Record<SettingName, string | number | boolean | null>;

  let got = $state.raw<SettingsAnswer | null>(null);
  let draft = $state<Draft | null>(null);
  let errors = $state.raw<Partial<Record<string, string>>>({});
  let failed = $state("");
  /** What became of the last press, and the fields it was about. */
  let told = $state.raw<{ about: string; words: string; done: boolean; lost?: boolean; saved?: boolean } | null>(null);
  /** How often a save found Serve gone. */
  let losses = 0;
  let saving = $state(false);
  /** The saves that went through: a question asked before one is out of date. */
  let writes = 0;
  let restarting = $state(false);
  /** Why the last restart failed, and what was in use when it was asked for. */
  let unrestarted = $state.raw<{ inUse: string; why: string } | null>(null);
  let poller: ReturnType<typeof poll> | undefined;

  const changed = $derived(!!got && !!draft && differs(draft as Settings, got.settings).length > 0);
  $effect(() => void (dirty = changed));
  const holds = $derived(!!told && told.about === JSON.stringify(draft) && !(told.done && changed));
  const tell = (words: string, done = false, lost = false, saved = false) => (told = { about: JSON.stringify(draft), words, done, lost, saved });

  /** Saved, and not yet in use. */
  // a port given at the start, or one another program had, differs from the
  // saved one for no reason to act on
  const later = $derived(got ? differs(got.settings, got.active).filter((name) => !(name === "port" && (got!.port_given || got!.port_taken))) : []);
  // the engine's restart applies everything but the port, which Serve holds
  const engineLater = $derived(later.filter((name) => name !== "port"));
  const portLater = $derived(later.includes("port"));
  const savedWords = (waiting: readonly SettingName[]) =>
    !waiting.length ? "Saved."
      : !waiting.includes("port") ? "Saved. Restart the engine to use it."
      : waiting.length === 1 ? "Saved. Start Torviello Serve again to use it."
      : "Saved. Restart the engine to use it; the port needs Torviello Serve started again.";
  // what a save left to do is read from what still waits, not remembered
  const said = $derived(holds ? (told!.saved ? savedWords(later) : told!.words) : changed ? "Not saved yet." : "");
  const loaded = $derived((models ?? []).filter((m) => m.state === "loaded").length);
  const downloads = $derived((models ?? []).filter((m) => m.state === "downloading").length);
  const interrupted = $derived(
    [
      "Requests being answered fail.",
      loaded ? `${loaded} loaded ${loaded === 1 ? "model" : "models"} must be loaded again.` : "",
      downloads ? `${downloads} ${downloads === 1 ? "download under way stops" : "downloads under way stop"}.` : "",
    ].filter(Boolean).join(" "),
  );
  const shown = (value: unknown) => (value === true ? "on" : value === false ? "off" : String(value));
  const fields = $derived(FIELDS.filter((f) => f.name !== "neural_engine" || got?.settings.neural_engine !== null));
  const range = (name: SettingName) => {
    const limit = got?.limits[name];
    return limit ? ` From ${limit.min.toLocaleString("en-US")} to ${limit.max.toLocaleString("en-US")}.` : "";
  };
  const aboutOf = (field: (typeof FIELDS)[number]) =>
    field.name === "port" && got?.port_given
      ? `The number at the end of this page's address. This start was given a port with --port, and uses ${got.active.port}; the saved port is used at the next start without --port.`
      : field.name === "port" && got?.port_taken
        ? `Port ${got.port_taken} was taken by another program, so this page is at ${got.active.port}. Torviello Serve tries ${got.port_taken} again at its next start, or save another one.`
        : field.about;
  // a port outside the range leads nowhere, so no address is named for it
  const moved = $derived.by(() => {
    const port = draft?.port;
    const limit = got?.limits.port;
    const usable = typeof port === "number" && (!limit || (port >= limit.min && port <= limit.max));
    // the address of a taken port is another program's
    return usable && got && !got.port_given && port !== got.active.port && port !== got.port_taken ? addressOf(port) : "";
  });

  /** Takes a new answer. A field still holding `before` follows it; one that was typed in stays. */
  function take(answer: SettingsAnswer, before: Draft | undefined = got?.settings): void {
    const next: Draft = { ...answer.settings };
    for (const { name } of FIELDS) if (draft && before && draft[name] !== before[name]) next[name] = draft[name];
    draft = next;
    got = answer;
  }

  async function ask(): Promise<void> {
    const asked = writes;
    const lostBefore = losses;
    try {
      const answer = await api.settings();
      if (asked !== writes) return;
      // Serve answers again, so what said it was gone is no longer so
      if (told?.lost && losses === lostBefore) told = null;
      take(answer);
      failed = "";
    } catch (error) {
      failed = readFailure(error);
    }
  }

  let form = $state<HTMLFormElement>();

  /** A marked field may be above or below what is in view. */
  async function refuse(reasons: Partial<Record<string, string>>): Promise<void> {
    errors = reasons;
    await tick();
    const field = form?.querySelector('[aria-invalid="true"], .tv-switch__error:not(:empty)');
    field?.scrollIntoView?.({ block: "center" });
  }

  async function save(event: SubmitEvent): Promise<void> {
    event.preventDefault();
    if (saving || !draft || !got) return;
    const empty = Object.fromEntries(
      fields.filter((f) => f.name !== "model_dir" && draft![f.name] === null && got!.settings[f.name] !== null).map((f) => [f.name, "Enter a number."]),
    );
    if (!changed && !Object.keys(empty).length) return void (said || tell("Nothing has changed.", true));
    errors = {};
    told = null;
    if (Object.keys(empty).length) {
      tell("Nothing was saved. Correct the marked fields.");
      return refuse(empty);
    }
    saving = true;
    const sent = { ...draft };
    try {
      const answer = await api.saveSettings(sent as Settings);
      writes++;
      take(answer, sent);
      tell("", true, false, true);
      failed = "";
    } catch (error) {
      const reasons = error instanceof ApiError ? error.fields : {};
      void refuse(reasons);
      const why = (error as Error).message;
      const lost = error instanceof Lost;
      if (lost) losses++;
      tell(Object.keys(reasons).length ? "Nothing was saved. Correct the marked fields." : error instanceof Unanswered ? why : `Nothing was saved. ${why}`, false, lost);
    }
    saving = false;
  }

  async function restart(): Promise<void> {
    if (restarting || !got) return;
    restarting = true;
    unrestarted = null;
    const inUse = JSON.stringify(got.active);
    const why = await onrestart();
    unrestarted = { inUse, why };
    await poller?.now();
    restarting = false;
  }

  onMount(() => {
    poller = poll(ask, () => every);
    return () => {
      poller?.stop();
      dirty = false;
    };
  });
</script>

{#snippet bar()}
  <h1>Settings</h1>
  <span class="tv-screen__space"></span>
  <SearchButton onclick={onsearch} />
{/snippet}

<AppScreen label="Settings" {bar}>
  <div class="settings">
    <p class="tv-alert" role="alert">{failed}</p>
    {#if got && draft}
      {#if later.length}
        <div class="later">
          <h2 tabindex="-1">Waiting for a restart</h2>
          {#each later as name (name)}
            <p>{labelOf(name)}: {shown(got.active[name])} now, {shown(got.settings[name])} after {name === "port" ? "Torviello Serve is started again" : "the restart"}.</p>
          {/each}
          {#if portLater}
            <p>Stop Torviello Serve and start it again, then open <strong>{addressOf(got.settings.port)}</strong>. If that port is taken, Serve says at its start which address it uses.</p>
          {/if}
          {#if engineLater.length}
            <p class="tv-type-muted">
              {portLater ? "Restarting the engine applies everything but the port." : ""} Restarting stops the engine for a moment. {interrupted}
            </p>
            <span><Button label="Restart the engine" size="compact" disabled={restarting || starting} onclick={restart} /></span>
            <!-- once other values are in use, the restart has happened after all -->
            <p class="tv-alert" role="alert">{unrestarted?.inUse === JSON.stringify(got.active) ? unrestarted.why : ""}</p>
          {/if}
        </div>
      {/if}
      <form bind:this={form} novalidate onsubmit={save}>
        {#each fields as field (field.name)}
          {#if field.name === "neural_engine"}
            <SwitchField label={field.label} hint={field.about} error={errors[field.name]} checked={draft.neural_engine === true}
              onchange={(on) => (draft!.neural_engine = on)} />
          {:else if field.name === "model_dir"}
            <TextField label={field.label} hint={field.about} error={errors[field.name]}
              bind:value={() => draft!.model_dir as string, (v) => (draft!.model_dir = String(v ?? ""))} />
          {:else}
            <TextField label={field.label} type="number" min={got.limits[field.name]?.min} max={got.limits[field.name]?.max}
              hint="{aboutOf(field)}{range(field.name)}{field.name === 'port' && moved ? ` The new address is ${moved}.` : ''}" error={errors[field.name]}
              bind:value={() => draft![field.name] as number | null, (v) => (draft![field.name] = v)} />
          {/if}
        {/each}
        <div class="save">
          <Button label="Save settings" type="submit" size="compact" />
          {#if changed}
            <Button label="Discard changes" variant="quiet" size="compact" onclick={() => ((draft = { ...got!.settings }), (errors = {}), (told = null))} />
          {/if}
          <p role="status" data-next>{said}</p>
        </div>
      </form>
    {:else if !failed}
      <Waiting label="Fetching the settings…" />
    {/if}
  </div>
</AppScreen>

<style>
  h2,
  p {
    margin: 0;
  }

  h2 {
    font-size: var(--tv-size-base);
  }

  .settings {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: var(--tv-space-6);
    max-width: 36rem;
    padding: var(--tv-space-4);
  }

  .later {
    display: grid;
    gap: var(--tv-space-2);
    padding: var(--tv-space-4);
    border: 1px solid var(--tv-accent-orange-light);
    border-radius: var(--tv-radius-panel);
    overflow-wrap: anywhere;
  }

  /* what became of a save is in view wherever the form is scrolled to */
  .save {
    position: sticky;
    bottom: 0;
    padding: var(--tv-space-3) 0;
    border-top: 1px solid var(--tv-border-glass);
    background: var(--tv-surface-base);
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-3);
  }
</style>
