<!-- Copyright (c) 2026 Torviello. -->
<!-- LP-17: the benchmark report page. Composes the shell, the head and two
     views of the same data behind an ARIA tablist: the plain-language story
     deck (default) and the technical report. Both views are in the document (so search and print see
     everything); the inactive one is `hidden`. -->
<script lang="ts">
  import BenchHeader from "../components/sections/BenchHeader.svelte";
  import StoryDeck from "../components/sections/StoryDeck.svelte";
  import TechAccelerator from "../components/sections/TechAccelerator.svelte";
  import TechMethod from "../components/sections/TechMethod.svelte";
  import TechResults from "../components/sections/TechResults.svelte";
  import TechStats from "../components/sections/TechStats.svelte";
  import LandingTemplate from "@torviello/design/src/layout/LandingTemplate.svelte";
  import NavBar from "@torviello/design/src/ui/organisms/NavBar.svelte";
  import SiteFooter from "@torviello/design/src/ui/organisms/SiteFooter.svelte";
  import ViewTabs from "@torviello/design/src/ui/molecules/ViewTabs.svelte";
  import { acceleratorSlide } from "../content/accelerator";
  import { views } from "../content/benchmark-copy";
  import type { BenchmarkReport } from "../content/benchmark-report";
  import { buildStory } from "../content/benchmark-story";
  import { siteNav } from "../content/home";
  import { cta, footer as footerContent } from "../content/landing";
  import { links } from "../content/site";
  import { footerFromRoot, fromRoot } from "../lib/site-links";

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

  // The Neural Engine run is a separate report: it opens the results, after the rules.
  const slides = $derived(buildStory(report).flatMap((slide) => (slide.id === "rules" ? [slide, acceleratorSlide] : [slide])));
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
  const DEPTH = 1;

  const ctaPrimary = { ...cta.primary, href: fromRoot(cta.primary.href, DEPTH) };
  const siteFooter = footerFromRoot(footerContent, DEPTH);
</script>

<LandingTemplate>
  {#snippet nav()}
    <NavBar links={siteNav(DEPTH)} currentHref={fromRoot(links.benchmark, DEPTH)} installHref={fromRoot(links.install, DEPTH)} />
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
      <TechResults {report} />
      <TechAccelerator />
      <TechMethod {report} />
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

  /* The deck's slides are snap points. Without one here, a tall window opens the
     page on the first slide and skips the heading and the tabs. The margin is
     taller than the nav bar, so the snap position is the top of the page. */
  .tv-benchpage__top:has(+ #view-panel-plain:not([hidden])) {
    scroll-snap-align: start;
    scroll-margin-top: calc(var(--tv-space-16) + var(--tv-space-12));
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
