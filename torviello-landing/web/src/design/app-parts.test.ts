// Copyright (c) 2026 Torviello.
// T-DSN-1: what the local app needs from the parts.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import Button from "@torviello/design/src/ui/atoms/Button.svelte";
import PictureBoxes from "@torviello/design/src/ui/molecules/PictureBoxes.svelte";
import Progress from "@torviello/design/src/ui/molecules/Progress.svelte";
import SelectField from "@torviello/design/src/ui/molecules/SelectField.svelte";
import TextField from "@torviello/design/src/ui/molecules/TextField.svelte";

test("a button can be disabled and can submit a form", () => {
  const plain = render(Button, { props: { label: "Load" } }).html;
  expect(plain).toContain('type="button"');
  expect(plain).not.toMatch(/ disabled[ =>]/);
  const off = render(Button, { props: { label: "Load", disabled: true, type: "submit" } }).html;
  expect(off).toContain('type="submit"');
  expect(off).toMatch(/ disabled[ =>]/);
});

test("a choice can show one text and give another, and can be disabled", () => {
  const options = ["plain", { value: "m-1", label: "Model one" }];
  const html = render(SelectField, { props: { id: "m", label: "Model", options, value: "m-1", disabled: true } }).html;
  expect(html).toMatch(/<option value="plain"[^>]*>plain</);
  expect(html).toMatch(/<option value="m-1"[^>]*>Model one</);
  expect(html).toMatch(/<select[^>]* disabled/);
});

test("a multiline field is a labelled textarea with its hint", () => {
  const html = render(TextField, { props: { label: "Labels", value: "cat", type: "multiline", hint: "One per line" } }).html;
  const area = /<textarea[^>]*>/.exec(html)![0];
  expect(html).toContain(`for="${/id="([^"]+)"/.exec(area)![1]}"`);
  expect(area).toMatch(/aria-describedby="[^"]+-hint"/);
  expect(html).toMatch(/>cat<\/textarea>/);
  expect(html).not.toContain("<input");
});

test("progress is a named native bar; without a total it has no value", () => {
  const known = render(Progress, { props: { label: "Downloading ResNet", value: 25, max: 100 } }).html;
  expect(known).toMatch(/<progress[^>]*aria-label="Downloading ResNet"/);
  expect(known).toMatch(/<progress[^>]*value="25"[^>]*max="100"|<progress[^>]*max="100"[^>]*value="25"/);
  const unknown = render(Progress, { props: { label: "Downloading", value: 25, max: null } }).html;
  expect(/<progress[^>]*>/.exec(unknown)![0]).not.toContain("value=");
});

test("a picture keeps its name, and its text is text", () => {
  const html = render(PictureBoxes, { props: { src: "blob:x", alt: "<b>cat</b>.png", boxes: [] } }).html;
  expect(html).toMatch(/<img[^>]*src="blob:x"/);
  expect(html).toContain('alt="&lt;b>cat&lt;/b>.png"');
});
