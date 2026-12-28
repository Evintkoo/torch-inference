// Copyright (c) 2026 Torviello.
// LP-24: every link that stays in the project leads to a page of this site that
// exists, down to the anchor. Only the repository itself, its issues, releases
// and downloads, and other sites lead out.
import { expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join, posix, resolve } from "node:path";
import { render } from "svelte/server";

import { buildDocsSite } from "../scripts/docs/build-site";
import { repoPages } from "../scripts/docs/repo-pages";
import results from "../src/content/benchmark-results.json";
import { parseReport } from "../src/content/benchmark-report";
import { links } from "../src/content/site";
import BenchmarkPage from "../src/pages/BenchmarkPage.svelte";
import CommercialPage from "../src/pages/CommercialPage.svelte";
import DocsPage from "../src/pages/DocsPage.svelte";
import LandingPage from "../src/pages/LandingPage.svelte";
import ReleasesPage from "../src/pages/ReleasesPage.svelte";
import { siteData } from "../scripts/docs-plugin";

const REPO = resolve(import.meta.dir, "..", "..", "..");
const site = buildDocsSite(join(REPO, "torviello-docs", "docs"), REPO, repoPages(REPO));
const benchmark = parseReport(structuredClone(results) as never);

/** Path on the site → the page as it is served. */
const pages = new Map<string, string>([
  ["index.html", render(LandingPage, { props: { benchmark } }).html],
  ["benchmark/index.html", render(BenchmarkPage, { props: { report: benchmark, sha256: "0" } }).html],
  ["commercial/index.html", render(CommercialPage, { props: {} }).html],
  ["releases/index.html", render(ReleasesPage, { props: {} }).html],
]);
const data = siteData(site);
for (const page of site.pages) {
  const chrome = render(DocsPage, { props: { site: data, current: page.out, loadSearch: async () => [] } }).html;
  pages.set(`docs/${page.out}`, chrome + page.html);
}

const hrefs = (html: string): string[] => [...html.matchAll(/\shref="([^"]*)"/g)].map((match) => match[1]!.replaceAll("&amp;", "&"));

test("every same-site link opens a page that exists, at an anchor that exists", () => {
  const broken: string[] = [];
  for (const [from, html] of pages) {
    for (const href of new Set(hrefs(html))) {
      if (/^(https?|mailto):/.test(href)) continue;
      const [path, hash] = href.split("#") as [string, string | undefined];
      let to = path ? posix.normalize(posix.join(posix.dirname(from), path)) : from;
      if (to === "docs/openapi.yaml") continue; // the download of the contract page
      if (to === "." || to === "./" || to.endsWith("/")) to = posix.join(to, "index.html");
      const target = pages.get(to);
      if (!target || (hash && !target.includes(`id="${hash}"`))) broken.push(`${from} -> ${href}`);
    }
  }
  expect(broken).toEqual([]);
});

test("the site's own pages never send a reader to a project document on GitHub", () => {
  const out = [...pages].filter(([path]) => !path.startsWith("docs/") && !path.startsWith("releases/"));
  for (const [path, html] of out) expect({ path, sent: hrefs(html).filter((href) => /\/(blob|tree)\//.test(href)) }).toEqual({ path, sent: [] });
  for (const href of Object.values(links)) expect(href).not.toMatch(/\/(blob|tree)\//);
  const sources = readdirSync(join(import.meta.dir, "..", "src"), { recursive: true, encoding: "utf8" }).filter((file) => /\.(svelte|ts)$/.test(file) && !file.includes(".test."));
  for (const file of sources) expect({ file, blob: /\/(blob|tree)\/main/.test(readFileSync(join(import.meta.dir, "..", "src", file), "utf8")) }).toEqual({ file, blob: false });
});

test("the API pages cover the whole contract", () => {
  const contract = Bun.YAML.parse(readFileSync(join(REPO, "torviello-engine", "contracts", "openapi.yaml"), "utf8")) as any;
  const page = (out: string) => site.pages.find((one) => one.out === out)!;
  const routes = Object.entries(contract.paths).flatMap(([path, item]) => Object.keys(item as object).filter((key) => key !== "parameters").map((method) => `${method.toUpperCase()} ${path}`));
  const text = page("api-reference.html").headings.map((heading) => heading.text);
  expect(routes.length).toBeGreaterThan(20);
  for (const route of routes) expect(text).toContain(route);
  const shapes = page("api-contract.html").headings.map((heading) => heading.text);
  for (const name of Object.keys(contract.components.schemas)) expect(shapes).toContain(name);
  for (const out of ["api-reference.html", "api-contract.html"]) expect(page(out).html).not.toMatch(/undefined|\[object/);
});
