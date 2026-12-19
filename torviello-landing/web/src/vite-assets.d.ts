// Copyright (c) 2026 Torviello.
// Vite asset imports consumed by the landing entry.
declare module "*.svg?url" {
  const src: string;
  export default src;
}
declare module "*.jpg" {
  const src: string;
  export default src;
}
declare module "*.webp" {
  const src: string;
  export default src;
}
declare module "*.png" {
  const src: string;
  export default src;
}
declare module "*.svg" {
  const src: string;
  export default src;
}

// LP-17: build-time benchmark data, provided by the vite plugin in vite.config.ts.
declare module "virtual:benchmark-report" {
  const data: { report: unknown; sha256: string };
  export default data;
}

// The docs site, built from the docs unit's Markdown by scripts/docs-plugin.ts.
declare module "virtual:docs-site" {
  import type { DocsSiteData } from "./content/docs-types";
  const data: DocsSiteData;
  export default data;
}
declare module "virtual:docs-search" {
  import type { DocsSearchEntry } from "./content/docs-types";
  const entries: DocsSearchEntry[];
  export default entries;
}

// The brand mark source, read as text so the hero can extrude its outlines.
declare module "*.svg?raw" {
  const text: string;
  export default text;
}
