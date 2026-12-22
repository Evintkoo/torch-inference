// Copyright (c) 2026 Torviello.
// The download band: per-platform downloads beside the real install session.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import { installBand } from "../../content/landing";
import InstallBand from "./InstallBand.svelte";

const html = render(InstallBand, { props: { content: installBand } }).html;

test("the band is a labelled region with its heading and docs action", () => {
  expect(html).toContain('<section class="tv-terminal-band" id="download" aria-labelledby="tv-install-title">');
  expect(html).toContain('id="tv-install-title">Download. Unpack. Serve.</h2>');
  expect(html).toContain('id="download"');
  expect(html).toContain(">Read the docs</a>");
  // The rendered docs are part of this site: same tab.
  const docsLink = html.match(/<a class="tv-button tv-button--ghost" href="\.\/docs\/"[^>]*>/)?.[0] ?? "";
  expect(docsLink).not.toBe("");
  expect(docsLink).not.toContain("_blank");
  // The only link that leaves the site is the release page, and it opens safely.
  expect(html.match(/target="_blank"/g)).toHaveLength(1);
  expect(html).toContain('rel="noopener noreferrer"');
});

test("each platform has a direct download of the latest release", () => {
  for (const name of [
    "torviello-engine-macos-arm64.tar.gz",
    "torviello-engine-linux-x86_64.tar.gz",
    "torviello-engine-windows-x86_64.msi",
  ]) {
    expect(html).toContain(`href="https://github.com/Evintkoo/torch-inference/releases/latest/download/${name}"`);
  }
  expect(html).toContain("Checksums and all releases</a>");
});

test("the session is the real one: labelled by platform, not as invented", () => {
  expect(html).not.toContain("Illustrative example");
  expect(html).toContain("macOS, Apple silicon");
  expect(html).toContain(">../../bin/torviello-engine</span>");
  expect(html).not.toContain("pip install");
  expect(html).toContain("tv-showcase-card--bare");
});

const panel = (id: string): string => {
  const start = html.indexOf(`id="view-panel-${id}"`);
  const next = html.indexOf('id="view-panel-', start + 1);
  return html.slice(start, next === -1 ? undefined : next);
};

test("three platform tabs, macOS first and alone visible (LP3-11)", () => {
  expect(html.match(/role="tab"/g)).toHaveLength(3);
  expect(html.match(/role="tabpanel"/g)).toHaveLength(3);
  expect(panel("macos")).not.toContain(" hidden");
  expect(panel("linux")).toContain(" hidden");
  expect(panel("windows")).toContain(" hidden");
});

test("each platform shows its own commands, and only macOS shows engine log lines", () => {
  expect(panel("macos")).toContain("torviello-engine-macos-arm64.tar.gz");
  expect(panel("macos")).toContain("Engine started");
  expect(panel("linux")).toContain("torviello-engine-linux-x86_64.tar.gz");
  expect(panel("linux")).toContain("sha256sum");
  expect(panel("linux")).not.toContain("macos");
  expect(panel("linux")).not.toContain("Engine started");
  expect(panel("windows")).toContain("msiexec /i torviello-engine-windows-x86_64.msi /qn");
  expect(panel("windows")).not.toContain("tar -xzf");
  expect(panel("windows")).not.toContain("Engine started");
});
