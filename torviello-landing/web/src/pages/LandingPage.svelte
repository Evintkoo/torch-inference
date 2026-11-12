<!-- Copyright (c) 2026 Torviello. -->
<!-- Landing redesign, fourth round (ticket 0052): one idea, the path of a
     request. Order: hero (the path) -> documented session (proof) ->
     capability ledger (#product) -> guarantees -> pending proof band ->
     audiences (#use-cases) -> illustrative install terminal -> closing ->
     footer (#community). Every fact is from the engine contract or README;
     the only verified transcript is the documented engine session; the
     pip/serve example keeps its visible ILLUSTRATIVE label. -->
<script lang="ts">
  import AudienceList from "../components/organisms/AudienceList.svelte";
  import CapabilityLedger from "../components/organisms/CapabilityLedger.svelte";
  import CtaBand from "../components/organisms/CtaBand.svelte";
  import Guarantees from "../components/organisms/Guarantees.svelte";
  import HeroPanel from "../components/organisms/HeroPanel.svelte";
  import ProofBand from "../components/organisms/ProofBand.svelte";
  import SessionBand from "../components/organisms/SessionBand.svelte";
  import NavBar from "../components/ui/NavBar.svelte";
  import SiteFooter from "../components/sections/SiteFooter.svelte";
  import TerminalCard from "../components/sections/TerminalCard.svelte";
  import Icon from "../components/ui/Icon.svelte";
  import LandingTemplate from "../template/LandingTemplate.svelte";

  const repo = "https://github.com/Evintkoo/torch-inference";
  const installHref = `${repo}/blob/main/torviello-docs/docs/INSTALL.md`;
  const docsHref = `${repo}/tree/main/torviello-docs`;
  const contractHref = `${repo}/blob/main/torviello-engine/contracts/openapi.yaml`;

  const navLinks = [
    { label: "Product", href: "#product" },
    { label: "Use Cases", href: "#use-cases" },
    { label: "Docs", href: docsHref, external: true },
    { label: "Community", href: "#community" },
  ];

  // The four stages of the contract path (openapi.yaml + engine README).
  const pathStages = [
    {
      name: "Request",
      fact: "A local HTTP call. The default bind is loopback.",
      evidence: "127.0.0.1:8000",
    },
    {
      name: "Admission",
      fact: "A bearer token is required. The engine owns admission and limits.",
      evidence: "Authorization: Bearer",
    },
    {
      name: "Model",
      fact: "Initialized once, even under concurrent calls. Unload waits for work in flight.",
      evidence: "POST /models/{modelId}/load",
    },
    {
      name: "Result",
      fact: "One result envelope on success, a problem document on failure.",
      evidence: "application/problem+json",
    },
  ];

  // The documented engine session — the only transcript presented as verified.
  const engineSession = {
    commands: ["torviello-engine --help", "TORCH_PORT=8000 torviello-engine"],
    output:
      '{"event":"startup","version":"1.0.0","correlation_id":"…","message":"engine started"}',
  };
  const sessionFields = [
    { key: "event", value: "startup", note: "says what happened." },
    { key: "version", value: "1.0.0", note: "is the engine version." },
    { key: "correlation_id", value: "…", note: "is elided in the documentation." },
    { key: "message", value: "engine started", note: "is the human-readable summary." },
  ];

  const ledgerRows = [
    { route: "GET /health · GET /metrics", purpose: "Readiness and metrics for whoever runs the engine.", status: "implemented" },
    { route: "GET /models", purpose: "The validated model catalog.", status: "implemented" },
    { route: "POST /models/{modelId}/download", purpose: "Local acquisition with digest verification and progress events.", status: "implemented" },
    { route: "POST /models/{modelId}/load", purpose: "Load and unload with reference counting and a capacity policy.", status: "implemented" },
    { route: "POST /classify", purpose: "Image classification with ordered top-k results.", status: "implemented" },
    { route: "POST /detect", purpose: "Object detection.", status: "specified" },
    { route: "POST /tts", purpose: "Speech synthesis, with a streaming variant.", status: "specified" },
    { route: "POST /stt", purpose: "Speech transcription.", status: "specified" },
    { route: "POST /v1/chat/completions", purpose: "An optional assistant proxy.", status: "specified" },
  ] as const;

  const guarantees = [
    { statement: "Binds to loopback.", evidence: "127.0.0.1:8000 is the default local bind." },
    { statement: "Authentication is on.", evidence: "The shipped configuration cannot disable it." },
    { statement: "Failures name themselves.", evidence: "RFC 9457 problem documents with stable engine extensions." },
    { statement: "No account required.", evidence: "No control plane and no outbound network once assets are prepared." },
  ];

  // LP-04: labels only — the band renders pending states, no numbers.
  const proofMetrics = [{ label: "p99 latency" }, { label: "Throughput" }, { label: "Cold start" }];

  const audiences = [
    {
      name: "For builders",
      statement: "From idea to impact.",
      body: "The inference engine that moves with you, from notebooks to production.",
      action: { label: "Start building", href: installHref, icon: "arrow-right" },
    },
    {
      name: "For AI teams",
      statement: "Build, deploy, scale together.",
      body: "A unified inference engine for researchers, engineers, and product teams.",
      action: { label: "Read the docs", href: docsHref, external: true, icon: "book-open" },
    },
    {
      name: "For real-world AI",
      statement: "Models in motion.",
      body: "Efficient, adaptable, and ready for production use cases.",
      action: { label: "See it on GitHub", href: repo, external: true, icon: "github" },
    },
  ];

  // LP-06: the pip/serve example stays visibly ILLUSTRATIVE (BC-06 carried).
  const terminalExample = {
    commands: ["pip install torviello", "torviello serve --model my-model"],
    steps: ["Loading model...", "Optimizing graph...", "Starting inference server...", "Ready."],
  };
</script>

<LandingTemplate>
  {#snippet nav()}
    <NavBar links={navLinks} getStartedHref={installHref} githubHref={repo} />
  {/snippet}

  {#snippet children()}
    <HeroPanel
      lead="Built to"
      finale="infer"
      body="Torviello is an AI-native inference engine that runs on your machine. Classify images today; speech, detection, and an assistant proxy are specified in the contract."
      primaryLabel="Get Started"
      primaryHref={installHref}
      ghostLabel="View on GitHub"
      githubHref={repo}
      trust={["MIT licensed", "Runs on your machine"]}
      stages={pathStages}
    />

    <SessionBand session={engineSession} fields={sessionFields} />

    <CapabilityLedger rows={[...ledgerRows]} {contractHref} />

    <Guarantees items={guarantees} />

    <ProofBand metrics={proofMetrics} />

    <AudienceList rows={audiences} />

    <div class="tv-terminal-band">
      <div class="tv-terminal-band__copy">
        <h2 class="tv-section__title">Up and running in minutes.</h2>
        <p class="tv-section__sub">
          Install the package, point it at a model, and serve. The docs walk through every
          step, from local experiments to production deployments.
        </p>
        <a class="tv-button tv-button--ghost" href={docsHref} target="_blank" rel="noopener noreferrer"
          ><Icon name="book-open" />Read the docs</a
        >
      </div>
      <div class="tv-terminal-band__terminal">
        <TerminalCard commands={terminalExample.commands} steps={terminalExample.steps} />
      </div>
    </div>

    <CtaBand
      heading="Start building today."
      body="From install to a running server, the docs walk you through every step."
      primaryLabel="Get Started"
      primaryHref={installHref}
      ghostLabel="View on GitHub"
      githubHref={repo}
    />
  {/snippet}

  {#snippet footer()}
    <SiteFooter id="community" />
  {/snippet}
</LandingTemplate>
