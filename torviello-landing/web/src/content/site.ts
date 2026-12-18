// Copyright (c) 2026 Torviello.
// The one place the landing page's external destinations are written down.
const repo = "https://github.com/Evintkoo/torch-inference";

export const links = {
  repo,
  issues: `${repo}/issues`,
  install: `${repo}/blob/main/torviello-docs/docs/INSTALL.md`,
  // Same-site pages built into the Pages artifact next to the landing page.
  docs: "./docs/",
  benchmark: "./benchmark/",
  contract: `${repo}/blob/main/torviello-engine/contracts/openapi.yaml`,
} as const satisfies Record<string, string>;
