/* Copyright (c) 2026 Torviello. */
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

import { benchmarkReport } from "./scripts/benchmark-plugin";
import { docsSite } from "./scripts/docs-plugin";

// The Svelte plugin is imported lazily: some config bundlers drop the named
// static import during config transformation, so resolve it at config time.
export default defineConfig(async () => {
  const { svelte } = await import("@sveltejs/vite-plugin-svelte");
  return {
    plugins: [svelte(), benchmarkReport(), docsSite()],
    build: {
      // The static entries; the docs plugin adds one per docs page.
      rollupOptions: {
        input: {
          main: fileURLToPath(new URL("./index.html", import.meta.url)),
          benchmark: fileURLToPath(new URL("./benchmark/index.html", import.meta.url)),
          commercial: fileURLToPath(new URL("./commercial/index.html", import.meta.url)),
          releases: fileURLToPath(new URL("./releases/index.html", import.meta.url)),
        },
      },
    },
    // Relative asset base: the site must work under any mount path —
    // GitHub Pages serves the project site from /torch-inference/ (ticket
    // 0047), a VM serves it from / — without rebuilding per target.
    base: "./",
    resolve: {
      // The design unit ships source only: its imports resolve from this unit.
      dedupe: ["svelte", "@fontsource/inter", "@fontsource/jetbrains-mono"],
      alias: {
        // GOV-12.07: design and media assets are imported from the owning unit.
        "@torviello/design": fileURLToPath(
          new URL("../../torviello-design", import.meta.url),
        ),
        "@torviello/media": fileURLToPath(
          new URL("../../torviello-media", import.meta.url),
        ),
        "@torviello/bench": fileURLToPath(
          new URL("../../torviello-bench", import.meta.url),
        ),
      },
    },
  };
});