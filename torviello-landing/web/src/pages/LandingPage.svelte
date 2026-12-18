<!-- Copyright (c) 2026 Torviello. -->
<!-- Landing redesign, fourth round (ticket 0052): one idea, the path of a
     request. Order: hero (the path) -> documented session (proof) ->
     capability ledger (#product) -> guarantees -> proof band (pending, or the benchmark headline, LP-17) ->
     audiences (#use-cases) -> illustrative install terminal -> closing ->
     footer (#community). The page only composes: copy and data live in
     content/landing.ts, destinations in content/site.ts. -->
<script lang="ts">
  import AudienceList from "../components/sections/AudienceList.svelte";
  import CapabilityLedger from "../components/sections/CapabilityLedger.svelte";
  import CtaBand from "../components/sections/CtaBand.svelte";
  import Guarantees from "../components/sections/Guarantees.svelte";
  import HeroPanel from "../components/sections/HeroPanel.svelte";
  import InstallBand from "../components/sections/InstallBand.svelte";
  import ProofBand from "../components/sections/ProofBand.svelte";
  import SessionBand from "../components/sections/SessionBand.svelte";
  import LandingTemplate from "../components/layout/LandingTemplate.svelte";
  import NavBar from "../components/layout/NavBar.svelte";
  import SiteFooter from "../components/layout/SiteFooter.svelte";
  import {
    audiences,
    contractAction,
    cta,
    docsAction,
    engineSession,
    footer as footerContent,
    guarantees,
    hero,
    installBand,
    ledgerRows,
    navItems,
    pathStages,
    proofMetrics,
    sessionFields,
  } from "../content/landing";
  import { guaranteesPhoto, ledgerPhoto, proofPhoto } from "../content/images";
  import { links } from "../content/site";
  import { proofSummary } from "../content/benchmark-derive";
  import type { BenchmarkReport } from "../content/benchmark-report";

  /** The validated benchmark report; absent only where no data is built in (tests). */
  let { benchmark = null }: { benchmark?: BenchmarkReport | null } = $props();
  const summary = $derived(benchmark ? proofSummary(benchmark) : null);
</script>

<LandingTemplate>
  {#snippet nav()}
    <NavBar links={navItems} getStartedHref={links.install} githubHref={links.repo} />
  {/snippet}

  {#snippet children()}
    <HeroPanel content={hero} stages={pathStages} />
    <SessionBand session={engineSession} fields={sessionFields} docs={docsAction} />
    <CapabilityLedger rows={ledgerRows} contract={contractAction} picture={ledgerPhoto} />
    <Guarantees items={guarantees} picture={guaranteesPhoto} />
    <ProofBand metrics={proofMetrics} picture={proofPhoto} {summary} />
    <AudienceList rows={audiences} />
    <InstallBand content={installBand} />
    <CtaBand content={cta} />
  {/snippet}

  {#snippet footer()}
    <SiteFooter id="community" content={footerContent} />
  {/snippet}
</LandingTemplate>
