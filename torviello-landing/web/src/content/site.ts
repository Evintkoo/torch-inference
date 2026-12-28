// Copyright (c) 2026 Torviello.
// The one place the site's destinations are written down. LP-24: a document of
// this project has a page on this site; only the repository itself, its issues,
// releases and downloads lead out.
const repo = "https://github.com/Evintkoo/torch-inference";
// The Release workflow publishes version-free asset names next to the versioned
// ones, so these links always resolve to the newest release.
const latest = `${repo}/releases/latest/download`;

export const links = {
  repo,
  issues: `${repo}/issues`,
  githubReleases: `${repo}/releases`,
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
  releases: "./releases/",
  apiReference: "./docs/api-reference.html",
  contract: "./docs/api-contract.html",
  sourceBuild: "./docs/engine.html",
  contributing: "./docs/contributing.html",
  license: "./docs/license.html",
  commercialLicense: "./docs/commercial-license.html",
  security: "./docs/security.html",
} as const satisfies Record<string, string>;
