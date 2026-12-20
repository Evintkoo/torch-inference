// Copyright (c) 2026 Torviello.
// All landing copy and section data (tickets 0041, 0052). Every fact comes
// from the engine contract or README; the only transcript presented as
// verified is the documented engine session, and the pip/serve example keeps
// its visible ILLUSTRATIVE label (LP-06, BC-06).
import { heroVisual } from "./images";
import { links } from "./site";
import type {
  Audience,
  CtaContent,
  EngineSession,
  FooterColumn,
  Guarantee,
  HeroContent,
  InstallBandContent,
  LedgerRow,
  NavItem,
  PathStage,
  ProofMetric,
  SessionField,
} from "./types";

export const navItems = [
  { label: "Product", href: "#product" },
  { label: "Use Cases", href: "#use-cases" },
  { label: "Benchmark", href: links.benchmark },
  { label: "Docs", href: links.docs },
  { label: "Community", href: "#community" },
] as const satisfies readonly NavItem[];

export const hero = {
  lead: "Built to",
  finale: "infer",
  body: "Torviello is an AI-native inference engine that runs on your hardware. The download starts, serves the API and loads the reference model format. The TorchScript build with libtorch classifies images, detects objects, and transcribes and synthesizes speech; ONNX classifies images and is arriving in the download.",
  primary: { label: "Get Started", href: "#download", icon: "arrow-right" },
  secondary: { label: "View on GitHub", href: links.repo, icon: "github", external: true },
  trust: ["Source-available", "Runs on your hardware"],
  picture: heroVisual,
} as const satisfies HeroContent;

// The four stages of the contract path (openapi.yaml + engine README).
export const pathStages = [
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
] as const satisfies readonly PathStage[];

// The documented engine session. The binary takes no flags (a `--help` run starts
// the server), so the session is the start command alone.
export const engineSession = {
  commands: ["TORCH_PORT=8000 torviello-engine"],
  output: '{"event":"startup","version":"1.0.0","correlation_id":"…","message":"engine started"}',
} as const satisfies EngineSession;

export const sessionFields = [
  { key: "event", value: "startup", note: "says what happened." },
  { key: "version", value: "1.0.0", note: "is the engine version." },
  { key: "correlation_id", value: "…", note: "is elided in the documentation." },
  { key: "message", value: "engine started", note: "is the human-readable summary." },
] as const satisfies readonly SessionField[];

export const ledgerRows = [
  { route: "GET /health · GET /metrics", purpose: "Readiness and metrics for whoever runs the engine.", status: "implemented" },
  { route: "GET /models", purpose: "The validated model catalog.", status: "implemented" },
  { route: "POST /models/{modelId}/download", purpose: "Local acquisition with digest verification and progress events.", status: "implemented" },
  { route: "POST /models/{modelId}/load", purpose: "Load and unload with reference counting and a capacity policy.", status: "implemented" },
  { route: "POST /classify", purpose: "Image classification with ordered top-k results.", status: "implemented" },
  { route: "POST /detect", purpose: "Object detection.", status: "implemented" },
  { route: "POST /tts", purpose: "Speech synthesis, with a streaming variant.", status: "implemented" },
  { route: "POST /stt", purpose: "Speech transcription.", status: "implemented" },
  { route: "POST /v1/chat/completions", purpose: "An optional assistant proxy.", status: "specified" },
] as const satisfies readonly LedgerRow[];

export const contractAction = {
  label: "Read the contract",
  href: links.contract,
  icon: "book-open",
  external: true,
} as const;

export const docsAction = {
  label: "Read the docs",
  href: links.docs,
  icon: "book-open",
} as const;

export const guarantees = [
  { statement: "Binds to loopback.", evidence: "127.0.0.1:8000 is the default local bind." },
  { statement: "Authentication is on.", evidence: "The shipped configuration cannot disable it." },
  { statement: "Failures name themselves.", evidence: "RFC 9457 problem documents with stable engine extensions." },
  { statement: "No account required.", evidence: "No control plane and no outbound network once assets are prepared." },
] as const satisfies readonly Guarantee[];

// LP-04: labels only — the band renders pending states, no numbers.
export const proofMetrics = [
  { label: "p99 latency" },
  { label: "Throughput" },
  { label: "Cold start" },
] as const satisfies readonly ProofMetric[];

export const audiences = [
  {
    name: "For builders",
    statement: "From idea to impact.",
    body: "The inference engine that moves with you, from a laptop to a server.",
    action: { label: "Start building", href: links.install, icon: "arrow-right" },
    mark: { form: "pair", workloads: ["classify-demo"] },
  },
  {
    name: "For AI teams",
    statement: "Build, deploy, scale together.",
    body: "A unified inference engine for researchers, engineers, and product teams.",
    action: { label: "Read the docs", href: links.docs, icon: "book-open" },
    mark: { form: "multiples", workloads: "all" },
  },
  {
    name: "For real-world AI",
    statement: "Models in motion.",
    body: "Local inference for images, objects and speech, on the TorchScript build.",
    action: { label: "See it on GitHub", href: links.repo, icon: "github", external: true },
    mark: { form: "pair", workloads: ["stt", "tts"] },
  },
] as const satisfies readonly Audience[];

// The download band links the newest release (built by the Release workflow)
// and shows the real session: the commands and log lines below were run against
// the macOS bundle that workflow produced. No model ships in the bundle, so the
// engine starts degraded until one is loaded; the docs cover that step. The
// bundle is the `engine` profile (no libtorch): TorchScript and ONNX models
// need their backend compiled in, so the copy names what the download runs.
export const installBand = {
  heading: "Download. Unpack. Serve.",
  body: "One self-contained engine bundle per platform, built and signed by the release workflow. Unpack it, start it, and call it on 127.0.0.1:8000: it serves the API, health and the model catalog, and loads the reference model format. Real image and speech models run on the TorchScript build with libtorch. The docs cover both.",
  docs: docsAction,
  downloads: [
    { label: "macOS arm64", href: links.downloadMacos, icon: "package" },
    { label: "Linux x86_64", href: links.downloadLinux, icon: "package" },
    { label: "Windows .msi", href: links.downloadWindows, icon: "package" },
  ],
  verify: { label: "Checksums and all releases", href: links.releases, icon: "arrow-right", external: true },
  example: {
    note: "macOS, Apple silicon",
    commands: [
      `curl -LO ${links.downloadMacos}`,
      "tar -xzf torviello-engine-macos-arm64.tar.gz && cd share/torviello",
      "../../bin/torviello-engine",
    ],
    steps: ["Device selected: cpu", "Inference pool configured", "Inference stages configured", "Engine started"],
  },
} as const satisfies InstallBandContent;

export const cta = {
  heading: "Start building today.",
  body: "From install to a running server, the docs walk you through every step.",
  primary: { label: "Get Started", href: "#download", icon: "arrow-right" },
  secondary: { label: "View on GitHub", href: links.repo, icon: "github", external: true },
} as const satisfies CtaContent;

export const footer = {
  tagline: "The execution layer for AI.",
  legal: "Source-available. Commercial use needs a license.",
  credits:
    "Image credit: the hero photograph is by Pierre Blaché, released under CC0 1.0 via Wikimedia Commons; graded to the brand palette.",
  columns: [
    {
      title: "Product",
      links: [
        { label: "Install", href: links.install },
        { label: "Docs", href: links.docs },
      ],
    },
    {
      title: "Resources",
      links: [
        { label: "Documentation", href: links.docs },
        { label: "API Reference", href: links.contract },
      ],
    },
    {
      title: "Community",
      links: [
        { label: "GitHub", href: links.repo },
        { label: "Issues", href: links.issues },
        { label: "Contributing", href: links.contributing },
      ],
    },
  ],
} as const satisfies { tagline: string; legal: string; credits: string; columns: readonly FooterColumn[] };
