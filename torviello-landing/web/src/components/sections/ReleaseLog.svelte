<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-08 #releases: the published releases, newest first. Nothing here is typed
     by hand; the deploy workflow reads the list from GitHub before each build. -->
<script lang="ts">
  import { linkAttrs } from "@torviello/design/src/lib/link";
  import Heading from "@torviello/design/src/typography/Heading.svelte";
  import { formatDate, releaseEntries, releaseUrl, type ReleaseEntry } from "../../content/releases";
  import { links } from "../../content/site";

  let { releases = releaseEntries }: { releases?: readonly ReleaseEntry[] } = $props();
</script>

<section class="tv-band" id="releases">
  <div class="tv-wrap tv-split">
    <div>
      <Heading lines={["Release log"]} />
      <p class="tv-type-muted">The newest versions of the engine, with their downloads and full notes.</p>
      <a class="tv-text-link" href="{links.repo}/releases" {...linkAttrs(true)}>All releases on GitHub</a>
    </div>
    <ol class="tv-releases">
      {#each releases.slice(0, 4) as release, i (release.version)}
        <li>
          <div class="tv-releases__id">
            <p class="tv-type-title-sm">{release.version}</p>
            <p class="tv-type-meta"><time datetime={release.date}>{formatDate(release.date)}</time></p>
            {#if i === 0}<p class="tv-type-meta tv-releases__latest">Latest</p>{/if}
          </div>
          <div>
            {#if release.title}
              <p class="tv-releases__title">{release.title}</p>
              {#if release.summary}<p class="tv-type-muted">{release.summary}</p>{/if}
            {:else if release.highlights.length > 0}
              {#each release.highlights as highlight}<p class="tv-releases__change">{highlight}</p>{/each}
            {:else}
              <p class="tv-type-muted">{release.changes} merged {release.changes === 1 ? "change" : "changes"}</p>
            {/if}
            <a class="tv-text-link" href={releaseUrl(release.version)} {...linkAttrs(true)}>Notes for {release.version}</a>
          </div>
        </li>
      {/each}
    </ol>
  </div>
</section>

<style>
  .tv-releases {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: 10rem minmax(0, 1fr);
    gap: var(--tv-space-2) var(--tv-space-6);
    padding: var(--tv-space-6) 0;
    border-top: 1px solid var(--tv-border-glass);
  }

  li p {
    margin: 0;
  }

  .tv-releases__title {
    font-size: var(--tv-size-md);
  }

  .tv-releases__change + .tv-releases__change {
    margin-top: var(--tv-space-2);
  }

  .tv-releases__latest {
    color: var(--tv-accent-secondary);
  }

  @media (max-width: 780px) {
    li {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
