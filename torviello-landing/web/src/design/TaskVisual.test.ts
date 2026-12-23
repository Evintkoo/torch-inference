// Copyright (c) 2026 Torviello.
// Each workload shows its own picture, not one wave for all four.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import TaskVisual from "@torviello/design/src/ui/molecules/TaskVisual.svelte";

const html = (task: "classify" | "detect" | "stt" | "tts") => render(TaskVisual, { props: { task } }).html;

test("the four tasks draw four different decorative pictures", () => {
  const all = [html("classify"), html("detect"), html("stt"), html("tts")];
  expect(new Set(all).size).toBe(4);
  for (const one of all) expect(one).toContain('aria-hidden="true"');
});

test("sound appears only where the task has audio", () => {
  for (const task of ["classify", "detect"] as const) expect(html(task)).not.toContain('data-part="wave"');
  for (const task of ["stt", "tts"] as const) expect(html(task)).toContain('data-part="wave"');
  expect(html("classify")).toContain('data-part="ranks"');
  expect(html("detect")).toContain('data-part="boxes"');
});
