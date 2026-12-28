// Copyright (c) 2026 Torviello.
// Copy and data of the home and commercial pages (ticket 0084, TD-01…TD-07).
// Facts come from the engine contract, the install guide and the benchmark
// report; no performance figure is written here.
import { links } from "./site";
import { fromRoot } from "../lib/site-links";

/** The site navigation, written for a page `depth` levels below the root. */
export function siteNav(depth: number, docsHref = fromRoot(links.docs, depth)) {
  const up = "../".repeat(depth) || "./";
  return [
    { label: "Engine", href: up },
    { label: "Benchmark", href: fromRoot(links.benchmark, depth) },
    { label: "Documentation", href: docsHref },
    { label: "API reference", href: fromRoot(links.apiReference, depth) },
    { label: "Releases", href: fromRoot(links.releases, depth) },
    { label: "Commercial", href: fromRoot(links.commercial, depth) },
  ];
}

/** The two tests the home page draws, by the names a visitor reads. */
export const resultTests = [
  { id: "classify-demo", name: "Demo classifier", inSentence: "a small demo model" },
  { id: "classify-resnet18", name: "ResNet-18", inSentence: "ResNet-18, on the CPU," },
] as const;

export const heroCopy = {
  lines: ["Run inference", "on your own", "hardware"],
  body: "Serve image and speech models through a local HTTP API. Keep the model and the data on a machine you control.",
  primary: { label: "Get started", href: "#install" },
  secondary: { label: "View benchmarks", href: links.benchmark },
} as const;

export const facts = [
  { label: "Interface", value: "Local HTTP API" },
  { label: "Workloads", value: "Vision & speech" },
  { label: "Runtime", value: "CPU or Apple Neural Engine" },
  { label: "Platforms", value: "macOS, Linux, Windows" },
] as const;

export const workloads = [
  { id: "classify", label: "Classify", title: "Classify an image", route: "POST /classify", body: "Send an image to a loaded classifier and receive its top predictions in order." },
  { id: "detect", label: "Detect", title: "Locate objects", route: "POST /detect", body: "Find objects in an image and return their positions for your application to draw." },
  { id: "stt", label: "Transcribe", title: "Transcribe speech", route: "POST /stt", body: "Turn a recorded speech sample into text with a compatible local model." },
  { id: "tts", label: "Synthesize", title: "Generate speech", route: "POST /tts", body: "Send text to a speech model and play the returned audio in your application." },
] as const;

export const builds = [
  { id: "onnx", label: "ONNX", body: "The ready-made download runs ONNX models on the CPU. On an Apple silicon Mac, image classifiers can also use the Neural Engine. Linux and Windows need x86-64." },
  { id: "torchscript", label: "TorchScript", body: "TorchScript needs the full source build with libtorch. The CPU figures above were measured with this build." },
] as const;

export const checks = [
  { id: "live", label: "Liveness", command: "curl -i http://127.0.0.1:8000/health/live", status: "HTTP 200", body: "The process is responding. Check readiness to see whether a model is loaded." },
  { id: "ready", label: "Readiness", command: "curl -i http://127.0.0.1:8000/health/ready", status: "HTTP 503", body: "Expected before a model is loaded. Load a compatible model and retry. If it persists, inspect the engine logs." },
] as const;

export const questions = [
  { question: "Where do requests go?", answer: "The default listener is 127.0.0.1:8000. Once the required model assets are in place, inference can run locally without a cloud account." },
  { question: "How does my app connect?", answer: "Use a bearer token for protected routes. Keep credentials in your application environment. The API contract describes errors and response formats." },
  { question: "Which packages have been tested?", answer: "The installation guide records a clean startup on macOS. It lists build and manifest checks for Linux and Windows. Verify startup and model execution on your target machine." },
] as const;

export const commercialTeaser = {
  lines: ["Building a product", "with Torviello"],
  body: "Review deployment options for internal tools, hosted services and software you distribute to customers.",
  action: { label: "Explore commercial use", href: links.commercial },
} as const;

export const deployments = ["Internal business application", "Hosted inference service", "Distributed desktop application", "Embedded device"] as const;
export const targets = ["macOS · Apple silicon", "Linux · x86-64", "Windows · x86-64", "Multiple platforms"] as const;

/** The local draft of an inquiry. Nothing is sent anywhere (TD-05). */
export function inquiry(use: string, platform: string): string {
  return `I’d like to discuss Torviello for this deployment: ${use} on ${platform}. Could you share applicable terms, pricing and support options?`;
}

export const discussion = [
  { question: "Internal applications", answer: "Describe the teams using the software, where models run and the number of installations. Include any restricted network requirements." },
  { question: "Hosted inference", answer: "Specify who operates the service, expected request volume, authentication needs and support expectations." },
  { question: "Desktop and embedded distribution", answer: "List target devices, expected distribution volume and how updates will reach users. Confirm redistribution rights in writing." },
  { question: "What is available today?", answer: "Noncommercial use is free under the source-available license. Commercial use needs a written license first. Pricing and service commitments need confirmation from the owner. This page does not submit requests or grant rights." },
] as const;
