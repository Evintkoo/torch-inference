// Copyright (c) 2026 Torviello.
// T-DSN-1: label, hint and error are tied to the input; typing is covered in
// tests/parts-interaction.test.ts.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import TextField from "@torviello/design/src/ui/molecules/TextField.svelte";

const inputOf = (props: Record<string, unknown>) => {
  const html = render(TextField, { props: { label: "Port", value: "8421", ...props } }).html;
  return { html, input: /<input[^>]*>/.exec(html)![0] };
};
const attr = (tag: string, name: string) => new RegExp(`${name}="([^"]*)"`).exec(tag)?.[1];

test("the label is tied to a text input", () => {
  const { html, input } = inputOf({});
  expect(html).toContain(`for="${attr(input, "id")}"`);
  expect(input).toContain('type="text"');
  expect(input).toContain('value="8421"');
  expect(input).not.toContain("aria-invalid");
  expect(input).not.toContain("aria-describedby");
});

test("hint and error describe the input and the error marks it invalid", () => {
  const { html, input } = inputOf({ hint: "1024 or higher", error: "Port is in use" });
  const [hint, error] = attr(input, "aria-describedby")!.split(" ");
  expect(html).toMatch(new RegExp(`id="${hint}"[^>]*>1024 or higher<`));
  expect(html).toMatch(new RegExp(`id="${error}"[^>]*>.*Port is in use`, "s"));
  expect(input).toContain('aria-invalid="true"');
});

test("number takes its limits, and disabled reaches the input", () => {
  const { input } = inputOf({ type: "number", value: 8421, min: 1024, max: 65535, disabled: true });
  expect(input).toContain('type="number"');
  expect(input).toContain('min="1024"');
  expect(input).toContain('max="65535"');
  expect(input).toContain("disabled");
});

test("two fields do not share ids", () => {
  const html = render(TextField, { props: { label: "A", value: "" } }).html;
  const other = render(TextField, { props: { label: "B", value: "" }, idPrefix: "b" }).html;
  expect(attr(html, "for")).not.toBe(attr(other, "for"));
});
