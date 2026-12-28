/* Copyright (c) 2026 Torviello. */
/**
 * LP-24: the documents outside the docs unit that the site links to, each with
 * its own page under /docs/. A docs page or a site component that links to a
 * document without a page here (or in SUMMARY.md) fails the build or the tests.
 */
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { apiPages } from "./api-pages";

export interface RepoPage {
  /** Path in the repository; links to it lead to this page. */
  source: string;
  out: string;
  navTitle: string;
  section: string;
  /** Opens its section right after the introduction instead of at the end. */
  first?: true;
  /** Written by the build, with links that are already page URLs. */
  generated?: { markdown: string; text?: string };
}

export const CONTRACT = "torviello-engine/contracts/openapi.yaml";

const COPIED: readonly RepoPage[] = [
  { source: "torviello-engine/README.md", out: "engine.html", navTitle: "Engine and source build", section: "Engine" },
  { source: "torviello-engine/packaging/README.md", out: "packaging.html", navTitle: "Packaging", section: "Engine" },
  { source: "torviello-serve/RUNBOOK.md", out: "serve-runbook.html", navTitle: "Server runbook", section: "Engine" },
  { source: "torviello-serve/monitoring/README.md", out: "monitoring.html", navTitle: "Monitoring", section: "Engine" },
  { source: "torviello-bench/evaluations/reports/2026-10-22-classify-cpu/summary.md", out: "classify-cpu-2026-10-22.html", navTitle: "Classification on CPU, October 2026", section: "Evaluations" },
  { source: "CONTRIBUTING.md", out: "contributing.html", navTitle: "Contributing", section: "Project" },
  { source: "SECURITY.md", out: "security.html", navTitle: "Security policy", section: "Project" },
  { source: "LICENSE", out: "license.html", navTitle: "License", section: "Project" },
  { source: "COMMERCIAL_LICENSE.md", out: "commercial-license.html", navTitle: "Commercial license", section: "Project" },
];

export function repoPages(repoRoot: string): RepoPage[] {
  const source = readFileSync(join(repoRoot, CONTRACT), "utf8");
  const api = apiPages(Bun.YAML.parse(source) as Record<string, unknown>, source);
  return [
    { source: "", out: "api-reference.html", navTitle: "API reference", section: "API", first: true, generated: { markdown: api.reference } },
    { source: CONTRACT, out: "api-contract.html", navTitle: "API contract", section: "API", generated: { markdown: api.contract, text: api.contractText } },
    ...COPIED,
  ];
}
