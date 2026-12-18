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
