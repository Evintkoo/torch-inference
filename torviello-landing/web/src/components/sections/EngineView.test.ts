// Copyright (c) 2026 Torviello.
// LP3-04, LP3-05: a 2D canvas with keyboard equivalents for every pointer action.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import EngineView from "./EngineView.svelte";

const html = render(EngineView, { props: { names: ["Request", "Admission", "Model", "Result"], selected: 2 } }).html;

test("the drawing is one labelled canvas naming the selected part", () => {
  expect(html.match(/<canvas/g)).toHaveLength(1);
  expect(html).toContain('role="img"');
  expect(html).toContain("Model part highlighted");
});

test("turning is a labelled range input and separating is a button", () => {
  expect(html).toMatch(/<input[^>]*type="range"/);
  expect(html).toContain("Turn");
  expect(html).toMatch(/<button[^>]*class="tv-engine__toggle"/);
});
