// Copyright (c) 2026 Torviello.
// Landing redesign, fourth round (ticket 0052, LP-05 superseded, AC-LP-14).
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import { audiences } from "../../content/landing";
import AudienceList from "./AudienceList.svelte";

const rows = audiences;

test("the section is the use-cases anchor with exactly three rows", () => {
  const html = render(AudienceList, { props: { rows } }).html;
  expect(html).toContain('id="use-cases"');
  expect(html).toContain(">Start where you are.</h2>");
  expect(html.match(/class="tv-audience"/g)).toHaveLength(3);
  expect(html).not.toContain("<h3");
});

test("each row keeps its statement, body, and action destination", () => {
  const html = render(AudienceList, { props: { rows } }).html;
  for (const row of rows) {
    expect(html).toContain(`>${row.statement}</p>`);
    expect(html).toContain(`href="${row.action.href}"`);
    expect(html).toContain(`>${row.action.label}</a>`);
  }
});

test("external actions open safely and every action pairs an icon", () => {
  const html = render(AudienceList, { props: { rows } }).html;
  const actions = html.match(/<a class="tv-button[^>]*>.*?<\/a>/gs) ?? [];
  expect(actions).toHaveLength(3);
  for (const a of actions) expect(a).toContain('class="tv-icon"');
  expect(actions.filter((a) => a.includes('rel="noopener noreferrer"'))).toHaveLength(2);
});

test("each row has a photo slot with intrinsic size, meaningful alt text and lazy loading (LP-15)", () => {
  const html = render(AudienceList, { props: { rows } }).html;
  const imgs = html.match(/<img [^>]*>/g) ?? [];
  expect(imgs).toHaveLength(3);
  for (const [index, img] of imgs.entries()) {
    const picture = rows[index]!.picture;
    expect(img).toContain(`width="${picture.width}"`);
    expect(img).toContain(`height="${picture.height}"`);
    expect(img).toContain(`alt="${picture.alt}"`);
    expect(img).toContain('loading="lazy"');
    expect(picture.alt.length).toBeGreaterThan(20);
  }
  expect(html.match(/<source type="image\/webp"/g)).toHaveLength(3);
});

test("no scrim is drawn: the text never overlaps the photo (LP-15)", () => {
  const html = render(AudienceList, { props: { rows } }).html;
  expect(html).not.toContain("scrim");
});
