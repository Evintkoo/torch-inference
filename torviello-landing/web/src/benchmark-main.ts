// Copyright (c) 2026 Torviello.
// Benchmark report entry (LP-17): the page opens on the view named in the URL
// hash (#technical), otherwise on the plain-language view.
import { mount } from "svelte";

import "./bootstrap";
import benchmark from "virtual:benchmark-report";
import { parseReport } from "./content/benchmark-report";
import BenchmarkPage from "./pages/BenchmarkPage.svelte";

const app = mount(BenchmarkPage, {
  target: document.getElementById("app") as HTMLElement,
  props: {
    report: parseReport(benchmark.report),
    sha256: benchmark.sha256,
    initialView: window.location.hash.slice(1),
  },
});

export default app;
