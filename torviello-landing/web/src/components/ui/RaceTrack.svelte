<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17 story: who takes part. One row per runner with its role in words, so
     nothing on this slide is decoration: the engine in the accent, rival
     servers, the no-server runners that set the ceiling, and any runner that
     sat out with its reason. -->
<script lang="ts">
  interface Runner {
    id: string;
    name: string;
    engine: boolean;
    sitsOut: string | null;
    role?: "engine" | "server" | "ceiling" | "extra";
  }

  const roleText = {
    engine: "Torviello",
    server: "Rival server",
    ceiling: "No server: the ceiling",
    extra: "The same engine with login on",
  } as const;

  let { runners, uid }: { runners: readonly Runner[]; uid: string } = $props();
</script>

<figure class="tv-race" aria-labelledby="{uid}-cap">
  <figcaption class="tv-race__cap" id="{uid}-cap">
    All runners start from the same line, on the same machine.
  </figcaption>
  <ul class="tv-race__lanes">
    {#each runners as runner (runner.id)}
      <li
        class="tv-race__lane"
        data-engine={runner.engine}
        data-sits-out={runner.sitsOut !== null}
        data-role={runner.role ?? "server"}
      >
        <span class="tv-race__name">{runner.name}</span>
        <span class="tv-race__role">{runner.sitsOut !== null ? `Sat out: ${runner.sitsOut}` : roleText[runner.role ?? "server"]}</span>
      </li>
    {/each}
  </ul>
</figure>

<style>
  .tv-race {
    margin: 0;
  }

  .tv-race__cap {
    margin-bottom: var(--tv-space-4);
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
  }

  .tv-race__lanes {
    display: grid;
    margin: 0;
    padding: 0;
    list-style: none;
    border-top: 1px solid var(--tv-border-panel-strong);
  }

  .tv-race__lane {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: var(--tv-space-1) var(--tv-space-6);
    padding: var(--tv-space-3) 0;
    border-bottom: 1px solid var(--tv-border-panel);
  }

  .tv-race__name {
    font-size: calc(var(--tv-size-body) * 1.125);
    font-weight: var(--tv-weight-semibold);
  }

  .tv-race__lane[data-engine="true"] .tv-race__name {
    color: var(--tv-action-primary);
  }

  .tv-race__role {
    color: var(--tv-text-muted);
    font-size: var(--tv-size-label);
  }

  .tv-race__lane[data-role="ceiling"] .tv-race__role,
  .tv-race__lane[data-sits-out="true"] .tv-race__role {
    font-style: italic;
  }
</style>
