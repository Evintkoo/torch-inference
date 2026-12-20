<!-- Copyright (c) 2026 Torviello. -->
<!-- The docs chrome: the landing page's own nav and footer around a sidebar, the
     article (static markup the page ships with, moved into place on mount),
     an "on this page" list and previous/next links. -->
<script lang="ts">
  import { onMount } from "svelte";

  import DocsPager from "../components/docs/DocsPager.svelte";
  import DocsSearch from "../components/docs/DocsSearch.svelte";
  import DocsSidebar from "../components/docs/DocsSidebar.svelte";
  import DocsToc from "../components/docs/DocsToc.svelte";
  import LandingTemplate from "../components/layout/LandingTemplate.svelte";
  import NavBar from "../components/layout/NavBar.svelte";
  import SiteFooter from "../components/layout/SiteFooter.svelte";
  import type { DocsSearchEntry, DocsSiteData } from "../content/docs-types";
  import { footer as footerContent } from "../content/landing";
  import { links } from "../content/site";
  import { renderDiagrams } from "../features/diagrams/render-diagrams";
  import { copyText } from "../features/copy-command/copy-command";
  import { footerFromRoot, fromRoot, relativeUrl } from "../lib/site-links";

  interface Props {
    site: DocsSiteData;
    /** The output path of the page being shown, e.g. "adr/0001-x.html". */
    current: string;
    loadSearch: () => Promise<readonly DocsSearchEntry[]>;
  }

  let { site, current, loadSearch }: Props = $props();

  // /docs/<current>: one level below the site root, plus one per directory.
  const depth = $derived(current.split("/").length);
  const up = $derived("../".repeat(depth));
  const docsHref = $derived(relativeUrl(current, "index.html"));
  const page = $derived(site.pages.find((candidate) => candidate.out === current));
  const navLinks = $derived([
    { label: "Home", href: up },
    { label: "Benchmark", href: `${up}benchmark/` },
    { label: "Docs", href: docsHref },
    { label: "Community", href: `${up}#community` },
  ]);
  const siteFooter = $derived(footerFromRoot(footerContent, depth));

  let menuOpen = $state(false);
  let slot: HTMLElement | undefined;

  onMount(() => {
    const article = document.getElementById("docs-article");
    if (article && slot) {
      slot.append(article);
      for (const pre of article.querySelectorAll("pre:not(.mermaid)")) {
        const button = document.createElement("button");
        button.type = "button";
        button.className = "tv-prose__copy";
        button.textContent = "Copy";
        button.setAttribute("aria-label", "Copy code");
        button.addEventListener("click", async () => {
          const ok = await copyText(pre.querySelector("code")?.textContent ?? "", navigator.clipboard);
          if (!ok) return;
          button.textContent = "Copied";
          setTimeout(() => (button.textContent = "Copy"), 2000);
        });
        pre.append(button);
      }
      void renderDiagrams(article);
    }
    // The browser tried the hash before the article was in the document.
    if (window.location.hash) document.getElementById(decodeURIComponent(window.location.hash.slice(1)))?.scrollIntoView();
  });
</script>

<LandingTemplate>
  {#snippet nav()}
    <NavBar links={navLinks} currentHref={docsHref} getStartedHref={fromRoot("#download", depth)} githubHref={links.repo} />
  {/snippet}

  <div class="tv-docs">
    <button
      type="button"
      class="tv-docs__toggle"
      aria-expanded={menuOpen}
      aria-controls="tv-docs-side"
      onclick={() => (menuOpen = !menuOpen)}
    >
      Docs menu
    </button>
    <aside id="tv-docs-side" class="tv-docs__side" data-open={menuOpen}>
      <DocsSearch {current} load={loadSearch} />
      <DocsSidebar pages={site.pages} {current} />
    </aside>
    <div class="tv-docs__main">
      <div bind:this={slot}></div>
      <DocsPager pages={site.pages} {current} />
    </div>
    <aside class="tv-docs__toc">
      <DocsToc headings={page?.headings ?? []} />
    </aside>
  </div>

  {#snippet footer()}
    <SiteFooter id="community" content={siteFooter} />
  {/snippet}
</LandingTemplate>

<style>
  .tv-docs {
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr) 200px;
    gap: var(--tv-space-12);
    padding: var(--tv-space-8) 0 var(--tv-space-16);
  }

  .tv-docs__side,
  .tv-docs__toc {
    position: sticky;
    top: 112px;
    align-self: start;
    max-height: calc(100vh - 136px);
    overflow-y: auto;
  }

  .tv-docs__main {
    min-width: 0;
  }

  .tv-docs__toggle {
    display: none;
    padding: var(--tv-space-2) var(--tv-space-4);
    background: transparent;
    border: 1px solid var(--tv-border-glass);
    border-radius: var(--tv-radius-control);
    color: var(--tv-text-primary);
    font-family: var(--tv-font-sans);
    font-size: var(--tv-size-label);
    cursor: pointer;
  }

  @media (max-width: 1100px) {
    .tv-docs {
      grid-template-columns: 220px minmax(0, 1fr);
      gap: var(--tv-space-8);
    }

    .tv-docs__toc {
      display: none;
    }
  }

  @media (max-width: 800px) {
    .tv-docs {
      grid-template-columns: minmax(0, 1fr);
      gap: var(--tv-space-4);
    }

    .tv-docs__toggle {
      display: block;
      justify-self: start;
    }

    .tv-docs__side {
      position: static;
      max-height: none;
      display: none;
    }

    .tv-docs__side[data-open="true"] {
      display: block;
    }
  }
</style>
