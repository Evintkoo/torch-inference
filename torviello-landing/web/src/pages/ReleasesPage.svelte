<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-08, LP-24: every published release with its full notes. Nothing here is
     typed by hand; scripts/sync-releases.ts reads it from GitHub. -->
<script lang="ts">
  import { linkAttrs } from "@torviello/design/src/lib/link";
  import LandingTemplate from "@torviello/design/src/layout/LandingTemplate.svelte";
  import Heading from "@torviello/design/src/typography/Heading.svelte";
  import Button from "@torviello/design/src/ui/atoms/Button.svelte";
  import NavBar from "@torviello/design/src/ui/organisms/NavBar.svelte";
  import SiteFooter from "@torviello/design/src/ui/organisms/SiteFooter.svelte";
  import { siteNav } from "../content/home";
  import { footer as footerContent } from "../content/landing";
  import releaseNotes from "../content/release-notes.json";
  import { formatDate, releaseEntries, releaseUrl, type ReleaseEntry } from "../content/releases";
  import { links } from "../content/site";
  import { footerFromRoot, fromRoot } from "../lib/site-links";

  interface Props {
    releases?: readonly ReleaseEntry[];
    /** Safe HTML per version, written by scripts/release-notes.ts. */
    notes?: Record<string, string>;
  }

  let { releases = releaseEntries, notes = releaseNotes }: Props = $props();

  // Served at /releases/, one level below the site root.
  const DEPTH = 1;
</script>

<LandingTemplate flush>
  {#snippet nav()}
    <NavBar links={siteNav(DEPTH)} currentHref={fromRoot(links.releases, DEPTH)} installHref={fromRoot(links.install, DEPTH)} />
  {/snippet}

  {#snippet children()}
    <div class="tv-band">
      <div class="tv-wrap">
        <Heading variant="page" lines={["Releases"]} />
        <p class="tv-allreleases__lede tv-type-muted">Every version of the engine, newest first.</p>
        <Button label="Install the latest version" href={fromRoot(links.install, DEPTH)} />
        {#each releases as release, i (release.version)}
          <section class="tv-allreleases__one" id="v{release.version}" aria-labelledby="title-{release.version}">
            <div>
              <h2 class="tv-type-title-sm" id="title-{release.version}">{release.version}</h2>
              <p class="tv-type-meta"><time datetime={release.date}>{formatDate(release.date)}</time></p>
              {#if i === 0}<p class="tv-type-meta tv-allreleases__latest">Latest</p>{/if}
              <a class="tv-text-link" href={releaseUrl(release.version)} {...linkAttrs(true)}>Downloads on GitHub</a>
            </div>
            <div class="tv-prose tv-allreleases__notes">{@html notes[release.version] ?? ""}</div>
          </section>
        {/each}
      </div>
    </div>
  {/snippet}

  {#snippet footer()}
    <SiteFooter id="community" content={footerFromRoot(footerContent, DEPTH)} />
  {/snippet}
</LandingTemplate>

<style>
  .tv-allreleases__lede {
    margin: var(--tv-space-6) 0;
  }

  .tv-allreleases__one {
    display: grid;
    grid-template-columns: 14rem minmax(0, 1fr);
    gap: var(--tv-space-6) var(--tv-space-12);
    margin-top: var(--tv-space-12);
    padding-top: var(--tv-space-12);
    border-top: 1px solid var(--tv-border-glass);
    scroll-margin-top: var(--tv-space-6);
  }

  h2,
  .tv-allreleases__one p {
    margin: 0 0 var(--tv-space-2);
  }

  .tv-allreleases__latest {
    color: var(--tv-accent-secondary);
  }

  /* LP-19: the lists of the notes are plain rows. */
  .tv-allreleases__notes :global(ul) {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .tv-allreleases__notes :global(li) {
    padding: var(--tv-space-2) 0;
    border-bottom: 1px solid var(--tv-border-panel);
  }

  .tv-allreleases__notes :global(h3) {
    margin-top: var(--tv-space-8);
  }

  @media (max-width: 780px) {
    .tv-allreleases__one {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
