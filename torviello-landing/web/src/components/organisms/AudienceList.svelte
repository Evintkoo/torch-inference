<!-- Copyright (c) 2026 Torviello. -->
<!-- Ticket 0052 (LP-05 superseded): three audience rows as a typographic
     list, one action each. No photography. -->
<script lang="ts">
  import Icon from "../ui/Icon.svelte";
  import type { IconName } from "../../lib/icons";

  interface Row {
    name: string;
    statement: string;
    body: string;
    action: { label: string; href: string; icon: IconName | string; external?: boolean };
  }
  let { rows }: { rows: Row[] } = $props();
</script>

<section id="use-cases" class="tv-audiences" aria-labelledby="tv-audiences-title">
  <h2 class="tv-section__title" id="tv-audiences-title">Start where you are.</h2>
  <ul class="tv-audiences__list">
    {#each rows as row (row.name)}
      <li class="tv-audience">
        <p class="tv-audience__name">{row.name}</p>
        <div class="tv-audience__text">
          <p class="tv-audience__statement">{row.statement}</p>
          <p class="tv-audience__body">{row.body}</p>
        </div>
        <a
          class="tv-button tv-button--ghost"
          href={row.action.href}
          target={row.action.external ? "_blank" : undefined}
          rel={row.action.external ? "noopener noreferrer" : undefined}
          ><Icon name={row.action.icon as IconName} />{row.action.label}</a
        >
      </li>
    {/each}
  </ul>
</section>
