<!-- Copyright (c) 2026 Torviello. -->
<!-- Logo, the screens as links, and what the engine is doing. -->
<script lang="ts">
  import Logo from "@torviello/design/src/ui/atoms/Logo.svelte";
  import NavLink from "@torviello/design/src/ui/atoms/NavLink.svelte";
  import StatusPill from "@torviello/design/src/ui/molecules/StatusPill.svelte";

  import type { Status } from "./api";
  import { bytes } from "./format";
  import { address, TABS, type Tab } from "./route";

  let { tab, engine, unreachable }: { tab: Tab; engine: Status["engine"] | null; unreachable: boolean } = $props();

  const SHOWN = {
    running: ["ok", "Engine running"],
    starting: ["busy", "Engine starting"],
    restarting: ["busy", "Engine restarting"],
    stopped: ["bad", "Engine stopped"],
  } as const;

  const shown = $derived(unreachable ? (["bad", "Not connected"] as const) : engine ? SHOWN[engine.state] : (["busy", "Connecting"] as const));
  const facts = $derived(
    !unreachable && engine?.state === "running"
      ? [engine.device, engine.memory_bytes === null ? null : bytes(engine.memory_bytes)].filter(Boolean).join(" · ")
      : "",
  );
</script>

<header class="head">
  <div class="tv-wrap head__row">
    <div class="head__brand">
      <Logo href={address("playground")} />
      <span class="tv-type-muted">Serve</span>
    </div>
    <nav class="head__nav" aria-label="Screens">
      {#each TABS as t (t.id)}
        <NavLink label={t.label} href={address(t.id)} current={tab === t.id} />
      {/each}
    </nav>
    <div class="head__engine">
      <StatusPill state={shown[0]} label={shown[1]} />
      {#if facts}<span class="tv-type-meta">{facts}</span>{/if}
    </div>
  </div>
</header>

<style>
  .head {
    border-bottom: 1px solid var(--tv-border-glass);
  }

  .head__row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-2) var(--tv-space-8);
    padding-block: var(--tv-space-3);
  }

  .head__brand,
  .head__engine {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--tv-space-2) var(--tv-space-3);
  }

  .head__nav {
    display: flex;
    gap: var(--tv-space-2);
  }

  .head__engine {
    margin-left: auto;
  }

  /* on a phone the engine stays beside the logo and the screens get their own row */
  @media (max-width: 40rem) {
    .head__nav {
      order: 1;
      width: 100%;
    }

    .head__engine {
      flex-direction: column;
      align-items: flex-end;
    }
  }
</style>
