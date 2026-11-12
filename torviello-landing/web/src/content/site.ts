// Copyright (c) 2026 Torviello.
// The one place the landing page's external destinations are written down.
const repo = "https://github.com/Evintkoo/torch-inference";

export const links = {
  repo,
  issues: `${repo}/issues`,
  install: `${repo}/blob/main/torviello-docs/docs/INSTALL.md`,
  docs: `${repo}/tree/main/torviello-docs`,
  contract: `${repo}/blob/main/torviello-engine/contracts/openapi.yaml`,
} as const satisfies Record<string, string>;
