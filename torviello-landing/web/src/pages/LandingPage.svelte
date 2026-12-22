<!-- Copyright (c) 2026 Torviello. -->
<!-- Ticket 0081 (LP3-01): the story in order. What it is (hero engine), how
     it works (#how), what it serves (#product), performance, install,
     operations, commercial licensing (#license), footer (#community). The
     page only composes: copy and data live in content/landing.ts,
     destinations in content/site.ts. -->
<script lang="ts">
  import CapabilityLedger from "../components/sections/CapabilityLedger.svelte";
  import Guarantees from "../components/sections/Guarantees.svelte";
  import HeroPanel from "../components/sections/HeroPanel.svelte";
  import InstallBand from "../components/sections/InstallBand.svelte";
  import LicenseBand from "../components/sections/LicenseBand.svelte";
  import ProofBand from "../components/sections/ProofBand.svelte";
  import SessionBand from "../components/sections/SessionBand.svelte";
  import LandingTemplate from "../components/layout/LandingTemplate.svelte";
  import NavBar from "../components/layout/NavBar.svelte";
  import SiteFooter from "../components/layout/SiteFooter.svelte";
  import {
    benchmarkBuild,
    contractAction,
    docsAction,
    engineSession,
    footer as footerContent,
    guarantees,
    hero,
    installBand,
    ledgerRows,
    licensing,
    navItems,
    operatorChecks,
    pathStages,
    platformEvidence,
    proofMetrics,
    sessionFields,
  } from "../content/landing";
  import { links } from "../content/site";
  import { proofSummary } from "../content/benchmark-derive";
  import type { BenchmarkReport } from "../content/benchmark-report";

  /** The validated benchmark report; absent only where no data is built in (tests). */
  let { benchmark = null }: { benchmark?: BenchmarkReport | null } = $props();
  const summary = $derived(benchmark ? proofSummary(benchmark) : null);
</script>

<LandingTemplate>
  {#snippet nav()}
    <NavBar links={navItems} getStartedHref="#download" githubHref={links.repo} />
  {/snippet}

  {#snippet children()}
    <HeroPanel content={hero} stages={pathStages} />
    <SessionBand session={engineSession} fields={sessionFields} docs={docsAction} />
    <CapabilityLedger rows={ledgerRows} contract={contractAction} />
    <ProofBand metrics={proofMetrics} {summary} build={benchmarkBuild} />
    <InstallBand content={installBand} />
    <Guarantees items={guarantees} checks={operatorChecks} platforms={platformEvidence} />
    <LicenseBand content={licensing} />
  {/snippet}

  {#snippet footer()}
    <SiteFooter id="community" content={footerContent} />
  {/snippet}
</LandingTemplate>
