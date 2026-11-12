<!-- Copyright (c) 2026 Torviello. -->
<!-- Landing redesign, fourth round (ticket 0052, LP-02): the asymmetric hero.
     A left-aligned display promise, a right-hand column with the body copy,
     the actions and the trust list, and beneath them the request path — the
     page's one idea. -->
<script lang="ts">
  import Icon from "../ui/Icon.svelte";
  import RequestPath from "./RequestPath.svelte";

  let {
    lead,
    finale,
    body,
    primaryLabel,
    primaryHref,
    ghostLabel,
    githubHref,
    trust,
    stages,
  }: {
    lead: string;
    finale: string;
    body: string;
    primaryLabel: string;
    primaryHref: string;
    ghostLabel: string;
    githubHref: string;
    trust: string[];
    stages: { name: string; fact: string; evidence: string }[];
  } = $props();
</script>

<section class="tv-hero">
  <div class="tv-hero__top">
    <h1 class="tv-hero__heading">
      <span class="tv-hero__line">{lead}</span>
      <span class="tv-hero__line">{finale}<span class="tv-hero__stop">.</span></span>
    </h1>
    <div class="tv-hero__aside">
      <p class="tv-hero__body-copy">{body}</p>
      <div class="tv-hero__actions">
        <a class="tv-button tv-button--primary" href={primaryHref}>
          <Icon name="arrow-right" />{primaryLabel}</a
        >
        <a
          class="tv-button tv-button--ghost"
          href={githubHref}
          target="_blank"
          rel="noopener noreferrer"><Icon name="github" />{ghostLabel}</a
        >
      </div>
      <ul class="tv-hero__trust">
        {#each trust as item (item)}<li>{item}</li>{/each}
      </ul>
    </div>
  </div>
  <RequestPath {stages} />
</section>
