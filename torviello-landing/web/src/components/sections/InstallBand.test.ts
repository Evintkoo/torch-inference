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
