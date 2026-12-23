// Copyright (c) 2026 Torviello.
// LP-17 story: one lane per runner on a common start line, the engine in the
// accent, rivals neutral, a runner that sat out drawn dashed with its reason.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import RaceTrack from "./RaceTrack.svelte";

const runners = [
  { id: "torviello", name: "Torviello engine", engine: true, sitsOut: null, role: "engine" },
  { id: "lit", name: "LitServe", engine: false, sitsOut: null, role: "server" },
  { id: "bento", name: "BentoML", engine: false, sitsOut: "could not start", role: "server" },
  { id: "raw", name: "Raw torch", engine: false, sitsOut: null, role: "ceiling" },
] as const;

const html = render(RaceTrack, { props: { runners, uid: "r" } }).html;

test("every runner has a named lane and the figure has a text description", () => {
  expect(html.match(/tv-race__lane"/g)).toHaveLength(4);
  expect(html).toContain(">Torviello engine<");
  expect(html).toContain("<figure");
  expect(html).toContain("All runners start from the same line");
});

test("the engine lane and the sat-out lane are distinguishable by more than colour", () => {
  expect(html).toContain('data-engine="true"');
  expect(html).toContain('data-sits-out="true"');
  expect(html).toContain("Sat out: could not start");
  });

test("every row says its role in words, and nothing on the slide is decoration", () => {
  expect(html).toContain(">Torviello<");
  expect(html).toContain(">Rival server<");
  expect(html).toContain("No server: the ceiling");
  expect(html).not.toContain("<svg");
});
