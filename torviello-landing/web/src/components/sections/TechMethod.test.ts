// Copyright (c) 2026 Torviello.
// LP-17: the technical method block — host manifest, protocol, contenders, workloads.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import fixture from "../../../tests/fixtures/benchmark-results.fixture.json";
import { parseReport } from "../../content/benchmark-report";
import TechMethod from "./TechMethod.svelte";

const report = parseReport(structuredClone(fixture));
const html = render(TechMethod, { props: { report } }).html;

test("the host manifest lists chip, cores, os, ram, power and prior load", () => {
  for (const text of ["FIXTURE chip (synthetic)", "FIXTURE OS", ">32 GB<", ">ac<", ">0.4<"]) expect(html).toContain(text);
});

test("the protocol lists runs, warm-up, window, concurrencies, budget, precision, batch and load generator", () => {
  expect(html).toContain(">1, 8<");
  expect(html).toContain(">20 s<");
  expect(html).toContain("FIXTURE load generator");
  expect(html).toContain(">fp32<");
});

test("contenders show kind, version, role and an excluded status with its reason", () => {
  expect(html.match(/tv-tech__contender"/g)).toHaveLength(5);
  expect(html).toContain("runtime");
  expect(html).toContain("Excluded");
  expect(html).toContain("FIXTURE: failed to start within the core budget");
});

test("workloads list route and model id", () => {
  expect(html).toContain("POST /detect");
  expect(html).toContain("detector-s");
});

test("tables are labelled with captions", () => {
  expect(html.match(/<caption/g)?.length).toBeGreaterThanOrEqual(2);
});
