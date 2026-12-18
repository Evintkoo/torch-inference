// Copyright (c) 2026 Torviello.
// Landing entry: the assembled landing page. The benchmark data is validated
// at build time by the vite plugin and again here before it reaches the page.
import { mount } from "svelte";

import "./bootstrap";
import benchmark from "virtual:benchmark-report";
import App from "./App.svelte";
import { parseReport } from "./content/benchmark-report";

const app = mount(App, {
  target: document.getElementById("app") as HTMLElement,
  props: { benchmark: parseReport(benchmark.report) },
});

export default app;
