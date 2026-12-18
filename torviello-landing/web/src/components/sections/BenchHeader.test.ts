// Copyright (c) 2026 Torviello.
// LP-17: the LOCAL-ONLY label, date and host are on the page head, always.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import fixture from "../../../tests/fixtures/benchmark-results.fixture.json";
import { parseReport } from "../../content/benchmark-report";
import BenchHeader from "./BenchHeader.svelte";

const report = parseReport(structuredClone(fixture));
const html = render(BenchHeader, { props: { report } }).html;

test("one h1, the LOCAL-ONLY label, the date and the host are shown", () => {
  expect(html.match(/<h1/g)).toHaveLength(1);
  expect(html).toContain(">LOCAL-ONLY<");
  expect(html).toContain("2026-12-03");
  expect(html).toContain("FIXTURE chip (synthetic)");
  expect(html).toContain("10 cores");
});

test("the scope sentence rules out cross-hardware and production claims", () => {
  expect(html).toContain("says nothing about other hardware or about production traffic");
});

test("the compact head keeps title, label, date and host but drops the long text", () => {
  const compact = render(BenchHeader, { props: { report, compact: true } }).html;
  expect(compact).toContain(">LOCAL-ONLY<");
  expect(compact).toContain("2026-12-03");
  expect(compact).not.toContain("says nothing about other hardware");
  expect(compact).not.toContain("tv-benchhead__intro");
});
