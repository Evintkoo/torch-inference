// Copyright (c) 2026 Torviello.
// T-DSN-1: a real file input; drop and the type check are covered in
// tests/parts-interaction.test.ts.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import FileDrop from "@torviello/design/src/ui/molecules/FileDrop.svelte";

const base = { label: "Add a photo", hint: "PNG or JPEG", accept: "image/png,image/jpeg", onfile: () => {} };

test("is a labelled, described file input that stays in the tab order", () => {
  const html = render(FileDrop, { props: base }).html;
  const input = /<input[^>]*>/.exec(html)![0];
  expect(input).toContain('type="file"');
  expect(input).toContain('accept="image/png,image/jpeg"');
  expect(input).not.toContain("disabled");
  expect(input).not.toContain("tabindex");
  const id = (attr: string) => new RegExp(`${attr}="([^"]+)"`).exec(input)![1]!;
  expect(html).toMatch(new RegExp(`id="${id("aria-labelledby")}"[^>]*>Add a photo<`));
  expect(html).toMatch(new RegExp(`id="${id("aria-describedby")}"[^>]*>PNG or JPEG<`));
  expect(html).toContain('role="status"');
});

test("disabled reaches the input", () => {
  const html = render(FileDrop, { props: { ...base, disabled: true } }).html;
  expect(/<input[^>]*>/.exec(html)![0]).toContain("disabled");
});
