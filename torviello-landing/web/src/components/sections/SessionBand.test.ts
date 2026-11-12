// Copyright (c) 2026 Torviello.
// Landing redesign, fourth round (ticket 0052, LP-10 superseded, AC-LP-11):
// the documented engine session as the hero's proof, with its event fields.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import SessionBand from "./SessionBand.svelte";

const session = {
  commands: ["torviello-engine --help", "TORCH_PORT=8000 torviello-engine"],
  output: '{"event":"startup","version":"1.0.0","correlation_id":"…","message":"engine started"}',
};
const fields = [
  { key: "event", value: "startup", note: "What happened." },
  { key: "version", value: "1.0.0", note: "The engine version." },
  { key: "correlation_id", value: "…", note: "Elided in the documentation." },
  { key: "message", value: "engine started", note: "A human-readable summary." },
];

const docs = {
  label: "Read the docs",
  href: "https://github.com/Evintkoo/torch-inference/tree/main/torviello-docs",
  icon: "book-open",
  external: true,
} as const;

test("the band heads itself and labels the window as the documented session", () => {
  const html = render(SessionBand, { props: { session, fields, docs } }).html;
  expect(html).toContain(">A real session.</h2>");
  expect(html).toContain("Documented engine session");
  expect(html).not.toContain("Illustrative example");
});

test("the band shows the documented commands and the startup event", () => {
  const html = render(SessionBand, { props: { session, fields, docs } }).html;
  expect(html).toContain(">torviello-engine --help</span>");
  expect(html).toContain(">TORCH_PORT=8000 torviello-engine</span>");
  expect(html).toContain('"event":"startup"');
});

test("the four startup-event fields are annotated beside the window (copy column first), in event order", () => {
  const html = render(SessionBand, { props: { session, fields, docs } }).html;
  expect(html.match(/class="tv-session__field"/g)).toHaveLength(4);
  const keys = fields.map((f) => html.indexOf(`>${f.key}</dt>`));
  expect(keys.every((p) => p > -1)).toBe(true);
  for (let i = 1; i < keys.length; i += 1) expect(keys[i - 1]).toBeLessThan(keys[i]!);
  // Every annotated field appears in the real event text.
  for (const f of fields) expect(session.output).toContain(`"${f.key}"`);
  expect(html.indexOf('class="tv-session__fields"')).toBeLessThan(html.indexOf('class="tv-session__window"'));
});

test("the band points evaluating visitors at the docs with a safe external link", () => {
  const html = render(SessionBand, { props: { session, fields, docs } }).html;
  const link = html.slice(html.indexOf("tv-button--ghost"), html.indexOf(">Read the docs</a>"));
  expect(link).toContain(`href="${docs.href}"`);
  expect(link).toContain('target="_blank"');
  expect(link).toContain('rel="noopener noreferrer"');
});
