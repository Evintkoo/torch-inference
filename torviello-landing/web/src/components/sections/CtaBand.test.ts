// Copyright (c) 2026 Torviello.
// Landing redesign (LP-07, AC-LP-7, ticket 0041) — the closing CTA band on
// the brand gradient with an inverse primary and a safe ghost action.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import CtaBand from "./CtaBand.svelte";

const content = {
  heading: "Start building today.",
  body: "From install to a running server — the docs walk you through every step.",
  primary: {
    label: "Get Started",
    href: "https://github.com/Evintkoo/torch-inference/blob/main/torviello-docs/docs/INSTALL.md",
    icon: "arrow-right",
  },
  picture: {
    src: "/close.jpg",
    width: 1600,
    height: 560,
    alt: "An orange line of light arriving at a lit horizon over dark water",
    sources: [{ type: "image/webp", srcset: "/close.webp 1600w" }],
  },
  secondary: { label: "View on GitHub", href: "https://github.com/torviello", icon: "github", external: true },
} as const;
const base = { content };

test("the CTA band renders its heading, supporting line, and both actions", () => {
  const html = render(CtaBand, { props: base }).html;
  expect(html).toContain(">Start building today.</h2>");
  expect(html).toContain("From install to a running server — the docs walk you through every step.");
  expect(html).toContain('class="tv-button tv-button--inverse" href="https://github.com/Evintkoo/torch-inference/blob/main/torviello-docs/docs/INSTALL.md"');
  expect(html).toContain(">Get Started</a>");
  expect(html).toContain(">View on GitHub</a>");
});

test("the ghost action stays a safe external link with a paired icon", () => {
  const html = render(CtaBand, { props: base }).html;
  const ghost = html.slice(html.indexOf("tv-button--ghost"), html.indexOf(">View on GitHub</a>"));
  expect(ghost).toContain('target="_blank"');
  expect(ghost).toContain('rel="noopener noreferrer"');
  expect(html).toContain('class="tv-icon"');
});

test("the closing band carries one lazy, sized image above its copy (LP-15)", () => {
  const html = render(CtaBand, { props: base }).html;
  const img = html.match(/<img [^>]*>/)?.[0] ?? "";
  expect(html.match(/<img /g)).toHaveLength(1);
  expect(img).toContain('loading="lazy"');
  expect(img).toContain('width="1600"');
  expect(img).toContain('height="560"');
  expect(html.indexOf("<img ")).toBeLessThan(html.indexOf("tv-cta__copy"));
});
