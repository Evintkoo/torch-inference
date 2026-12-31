/* Copyright (c) 2026 Torviello. */
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

// The Svelte plugin is imported lazily: some config bundlers drop the named
// static import during config transformation, so resolve it at config time.
export default defineConfig(async () => {
  const { svelte } = await import("@sveltejs/vite-plugin-svelte");
  return {
    plugins: [svelte()],
    // Relative asset paths, and no asset turned into a data: address: Serve can
    // then send a Content-Security-Policy that allows its own files only.
    base: "./",
    build: { assetsInlineLimit: 0 },
    resolve: {
      // The design unit ships source only: its imports resolve from this unit.
      dedupe: ["svelte", "@fontsource/inter", "@fontsource/jetbrains-mono"],
      alias: {
        // GOV-12.07: design assets are imported from the owning unit.
        "@torviello/design": fileURLToPath(new URL("../../torviello-design", import.meta.url)),
        // the sample photo belongs to the media unit
        "@torviello/media": fileURLToPath(new URL("../../torviello-media", import.meta.url)),
      },
    },
  };
});
