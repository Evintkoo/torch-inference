<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17: the benchmark report page. Composes the shell, the head and two
     views of the same data behind an ARIA tablist: the plain-language story
     deck (default) and the technical report. Both views are in the document (so search and print see
     everything); the inactive one is `hidden`. -->
<script lang="ts">
  import BenchHeader from "../components/sections/BenchHeader.svelte";
  import StoryDeck from "../components/sections/StoryDeck.svelte";
  import TechMethod from "../components/sections/TechMethod.svelte";
  import TechResults from "../components/sections/TechResults.svelte";
  import TechStats from "../components/sections/TechStats.svelte";
  import LandingTemplate from "../components/layout/LandingTemplate.svelte";
  import NavBar from "../components/layout/NavBar.svelte";
  import SiteFooter from "../components/layout/SiteFooter.svelte";
  import ViewTabs from "../components/ui/ViewTabs.svelte";
  import { views } from "../content/benchmark-copy";
  import type { BenchmarkReport } from "../content/benchmark-report";
  import { buildStory } from "../content/benchmark-story";
  import { cta, footer as footerContent } from "../content/landing";
  import { links } from "../content/site";

  interface Props {
    report: BenchmarkReport;
    sha256: string;
    initialView?: string;
  }

  let { report, sha256, initialView = "plain" }: Props = $props();

  // Seeded once from the prop, like a useState initializer.
  // svelte-ignore state_referenced_locally
  let active = $state(views.some((v) => v.id === initialView) ? initialView : "plain");

  function select(id: string): void {
    active = id;
    if (typeof history !== "undefined") history.replaceState(null, "", id === "plain" ? "#plain" : `#${id}`);
  }

  const slides = $derived(buildStory(report));
  const meta = $derived({ label: report.label, date: report.date, host: report.host.chip });

  /** "See the proof": switch to the technical view and start at its top. */
  function showProof(): void {
    select("technical");
    if (typeof window === "undefined") return;
    window.scrollTo({ top: 0 });
    document.getElementById("view-tab-technical")?.focus();
  }

  // This page is served one level down (/benchmark/), so same-site links written
  // for the landing page ("./docs/", "#download") must climb to the site root.
  const fromRoot = (href: string) =>
    href.startsWith("./") ? `../${href.slice(2)}` : href === "#download" ? "../#download" : href;

  const navLinks = [
    { label: "Home", href: "../" },
    { label: "Benchmark", href: "#top" },
    { label: "Docs", href: fromRoot(links.docs) },
    { label: "Community", href: "../#community" },
  ] as const;
  const ctaPrimary = { ...cta.primary, href: fromRoot(cta.primary.href) };
  const siteFooter = {
    ...footerContent,
    columns: footerContent.columns.map((column) => ({
      ...column,
      links: column.links.map((link) => ({ ...link, href: fromRoot(link.href) })),
    })),
  };
</script>

<LandingTemplate>
  {#snippet nav()}
    <NavBar links={navLinks} currentHref="#top" getStartedHref={fromRoot("#download")} githubHref={links.repo} />
  {/snippet}

  {#snippet children()}
    <div class="tv-benchpage__top">
      <BenchHeader {report} compact={active === "plain"} />
      <div class="tv-benchpage__switch">
        <ViewTabs {views} {active} label="Report view" onselect={select} />
      </div>
    </div>
    <div
      class="tv-benchpage__panel"
      id="view-panel-plain"
      role="tabpanel"
      aria-labelledby="view-tab-plain"
      hidden={active !== "plain"}
    >
      <StoryDeck {slides} {meta} actions={{ primary: ctaPrimary, secondary: cta.secondary }} onproof={showProof} />
    </div>
    <div
      class="tv-benchpage__panel tv-benchpage__panel--tech"
      id="view-panel-technical"
      role="tabpanel"
      aria-labelledby="view-tab-technical"
      hidden={active !== "technical"}
    >
      <TechMethod {report} />
      <TechResults {report} />
      <TechStats {report} {sha256} />
    </div>
  {/snippet}

  {#snippet footer()}
    <SiteFooter id="community" content={siteFooter} />
  {/snippet}
</LandingTemplate>

<style>
  /* Head and tabs read as one block: the canvas gap sits between blocks only. */
  .tv-benchpage__top {
    display: grid;
    gap: var(--tv-space-6);
  }

  .tv-benchpage__panel {
    min-width: 0;
  }

  .tv-benchpage__panel--tech {
    display: grid;
    gap: clamp(48px, 7vw, 96px);
  }

  .tv-benchpage__panel[hidden] {
    display: none;
  }
</style>
