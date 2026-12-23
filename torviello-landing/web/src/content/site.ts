// Copyright (c) 2026 Torviello.
// The one place the landing page's external destinations are written down.
const repo = "https://github.com/Evintkoo/torch-inference";
// The Release workflow publishes version-free asset names next to the versioned
// ones, so these links always resolve to the newest release.
const latest = `${repo}/releases/latest/download`;

export const links = {
  repo,
  issues: `${repo}/issues`,
  contributing: `${repo}/blob/main/CONTRIBUTING.md`,
  releases: `${repo}/releases/latest`,
  downloadMacos: `${latest}/torviello-engine-macos-arm64.tar.gz`,
  downloadLinux: `${latest}/torviello-engine-linux-x86_64.tar.gz`,
  downloadWindows: `${latest}/torviello-engine-windows-x86_64.msi`,
  checksums: `${latest}/checksums.txt`,
  // The rendered install page of the docs built next to the landing page.
  install: "./docs/INSTALL.html",
  // Same-site pages built into the Pages artifact next to the landing page.
  docs: "./docs/",
  benchmark: "./benchmark/",
  commercial: "./commercial/",
  license: `${repo}/blob/main/LICENSE`,
  commercialLicense: `${repo}/blob/main/COMMERCIAL_LICENSE.md`,
  security: `${repo}/blob/main/SECURITY.md`,
  contract: `${repo}/blob/main/torviello-engine/contracts/openapi.yaml`,
} as const satisfies Record<string, string>;
