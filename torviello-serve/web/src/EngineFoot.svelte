<!-- Copyright (c) 2026 Torviello. -->
<!-- What the engine is doing, where it runs and what it uses. -->
<script lang="ts">
  import StatusPill from "@torviello/design/src/ui/molecules/StatusPill.svelte";

  import type { Model, Status } from "./api";
  import { devices, memory } from "./format";

  let { engine, models, unreachable, waited }: {
    engine: Status["engine"] | null; models: readonly Model[] | null; unreachable: boolean; waited: boolean;
  } = $props();

  const loaded = $derived((models ?? []).filter((m) => m.state === "loaded").map((m) => m.runs_on));

  const SHOWN = {
    running: ["ok", "Engine running"],
    starting: ["busy", "Engine starting"],
    restarting: ["busy", "Engine restarting"],
    stopped: ["bad", "Engine stopped"],
  } as const;

  const shown = $derived(unreachable ? (["bad", "Not connected"] as const) : engine ? SHOWN[engine.state] : (["busy", "Connecting"] as const));
</script>

<div class="engine">
  {#if engine || unreachable || waited}<StatusPill state={shown[0]} label={shown[1]} bare />{/if}
  {#if !unreachable && engine?.state === "running"}
    <dl>
      <div><dt class="tv-type-muted">Runs on</dt><dd>{devices(loaded, engine.device)}</dd></div>
      <div><dt class="tv-type-muted">Memory</dt><dd>{memory(engine.memory_bytes)}</dd></div>
    </dl>
  {/if}
</div>

<style>
  .engine {
    display: grid;
    gap: var(--tv-space-2);
  }

  dl {
    display: grid;
    gap: var(--tv-space-1);
    margin: 0;
  }

  dl div {
    display: flex;
    justify-content: space-between;
    gap: var(--tv-space-2);
  }

  dt {
    white-space: nowrap;
  }

  dd {
    margin: 0;
    text-align: right;
    overflow-wrap: anywhere;
  }
</style>
