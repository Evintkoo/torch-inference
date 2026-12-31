// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import ReleaseLog from "./ReleaseLog.svelte";

const entry = (version: string, over = {}) => ({ version, date: "2026-12-27", title: "", summary: "", highlights: [] as string[], changes: 5, serve: false, ...over });

test("the newest release is marked and each row links to its own notes on this site (TD-08, LP-24)", () => {
  const releases = [entry("1.3.0", { title: "Faster images", summary: "Runs on the Neural Engine." }), entry("1.2.0"), entry("1.1.0", { changes: 1 }), entry("1.0.0", { highlights: ["A web UI"], changes: 9 })];
  const html = render(ReleaseLog, { props: { releases } }).html;
  expect(html.match(/>Latest</g)).toHaveLength(1);
  expect(html.indexOf("Latest")).toBeLessThan(html.indexOf("1.2.0"));
  expect(html).toContain("Faster images");
  expect(html).toContain("A web UI");
  expect(html).not.toContain("9 merged");
  expect(html).toContain("5 merged changes");
  expect(html).toContain("1 merged change<");
  expect(html).toContain('<time datetime="2026-12-27">27 December 2026</time>');
  expect(html).toContain('href="./releases/"');
  for (const v of ["1.3.0", "1.2.0", "1.1.0"]) expect(html).toContain(`./releases/#v${v}"`);
});

test("only the four newest releases are shown, and release text cannot add markup", () => {
  const releases = ["1.5.0", "1.4.0", "1.3.0", "1.2.0", "1.1.0"].map((v) => entry(v, { title: "<b>x</b>" }));
  const html = render(ReleaseLog, { props: { releases } }).html;
  expect(html.match(/<li/g)).toHaveLength(4);
  expect(html).not.toContain("<b>x</b>");
});
