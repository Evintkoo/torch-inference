// Copyright (c) 2026 Torviello.
// TD-08: release notes become HTML that cannot carry someone else's markup.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import { renderNotes } from "../scripts/release-notes";
import notes from "../src/content/release-notes.json";
import { releaseEntries } from "../src/content/releases";
import ReleasesPage from "../src/pages/ReleasesPage.svelte";

test("a pull request title cannot add markup, a script link or an image", () => {
  const html = renderNotes('## <img src=x onerror=alert(1)>\n\n* <script>alert(1)</script> [x](javascript:alert(1)) ![y](https://a.b/c.png) [z](https://a.b/"onclick=1)');
  expect(html).not.toMatch(/<(img|script)|href="javascript|"onclick/);
});

test("generated lines lose the author and link the pull request by number", () => {
  const html = renderNotes("## What's Changed\n* feat: a thing by @someone in https://github.com/Evintkoo/torch-inference/pull/7");
  expect(html).toContain("<h3>What");
  expect(html).toContain('feat: a thing <a href="https://github.com/Evintkoo/torch-inference/pull/7" target="_blank" rel="noopener noreferrer">#7</a>');
  expect(html).not.toContain("@someone");
});

test("the page shows every release with its notes and an anchor", () => {
  const html = render(ReleasesPage, { props: {} }).html;
  for (const { version } of releaseEntries) {
    expect(html).toContain(`id="v${version}"`);
    expect((notes as Record<string, string>)[version]!.length).toBeGreaterThan(0);
  }
  expect(html.match(/<h1/g)).toHaveLength(1);
  expect(html).toContain('href="../docs/INSTALL.html"');
});
