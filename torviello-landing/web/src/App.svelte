<!-- Copyright (c) 2026 Torviello. -->
<!-- Slice-one app: the assembled landing page. -->
<script lang="ts">
  import type { BenchmarkReport } from "./content/benchmark-report";
  import LandingPage from "./pages/LandingPage.svelte";

  let { benchmark = null }: { benchmark?: BenchmarkReport | null } = $props();
</script>

<LandingPage {benchmark} />
