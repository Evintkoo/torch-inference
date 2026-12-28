<!-- Copyright (c) 2026 Torviello. -->
<!-- TD-01: the story of the website design. The page only composes; copy and
     data live in content/home.ts and destinations in content/site.ts. -->
<script lang="ts">
  import CommercialTeaser from "../components/sections/CommercialTeaser.svelte";
  import FirstRunSection from "../components/sections/FirstRunSection.svelte";
  import HomeHero from "../components/sections/HomeHero.svelte";
  import OperationsSection from "../components/sections/OperationsSection.svelte";
  import ReleaseLog from "../components/sections/ReleaseLog.svelte";
  import ResultsSection from "../components/sections/ResultsSection.svelte";
  import WorkloadSection from "../components/sections/WorkloadSection.svelte";
  import LandingTemplate from "@torviello/design/src/layout/LandingTemplate.svelte";
  import NavBar from "@torviello/design/src/ui/organisms/NavBar.svelte";
  import SiteFooter from "@torviello/design/src/ui/organisms/SiteFooter.svelte";
  import { proofSummary } from "../content/benchmark-derive";
  import type { BenchmarkReport } from "../content/benchmark-report";
  import { siteNav } from "../content/home";
  import { footer as footerContent } from "../content/landing";
  import { links } from "../content/site";

  /** The validated benchmark report; absent only where no data is built in (tests). */
  let { benchmark = null }: { benchmark?: BenchmarkReport | null } = $props();
  const summary = $derived(benchmark ? proofSummary(benchmark) : null);
</script>

<LandingTemplate flush>
  {#snippet nav()}
    <NavBar links={siteNav(0)} currentHref="./" installHref={links.install} />
  {/snippet}

  {#snippet children()}
    <HomeHero />
    <WorkloadSection />
    <ResultsSection {summary} />
    <FirstRunSection />
    <OperationsSection />
    <ReleaseLog />
    <CommercialTeaser />
  {/snippet}

  {#snippet footer()}
    <SiteFooter id="community" content={footerContent} />
  {/snippet}
</LandingTemplate>
