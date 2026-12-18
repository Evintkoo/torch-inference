// Copyright (c) 2026 Torviello.
// Landing redesign, fourth round (ticket 0052, LP-02 superseded, AC-LP-10):
// the asymmetric hero and its request path.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import HeroPanel from "./HeroPanel.svelte";

const stages = [
  { name: "Request", fact: "A local HTTP call. The default bind is loopback.", evidence: "127.0.0.1:8000" },
  { name: "Admission", fact: "A bearer token is required.", evidence: "Authorization: Bearer" },
  { name: "Model", fact: "Loaded once, even under concurrent calls.", evidence: "POST /models/{modelId}/load" },
  { name: "Result", fact: "One envelope, or a problem document.", evidence: "application/problem+json" },
];

const content = {
  lead: "Built to",
  finale: "infer",
  body: "An AI-native inference engine that runs on your machine.",
  primary: {
    label: "Get Started",
    href: "https://github.com/Evintkoo/torch-inference/blob/main/torviello-docs/docs/INSTALL.md",
    icon: "arrow-right",
  },
  secondary: {
    label: "View on GitHub",
    href: "https://github.com/Evintkoo/torch-inference",
    icon: "github",
    external: true,
  },
  trust: ["Source-available", "Runs on your hardware"],
  picture: {
    src: "/hero.jpg",
    width: 1600,
    height: 686,
    alt: "A thin orange line of light passing through four glass plates in a row",
    sources: [{ type: "image/webp", srcset: "/hero.webp 1600w" }],
  },
} as const;
const base = { content, stages };

const text = (html: string) => html.replace(/<[^>]+>/g, "").replace(/\s+/g, " ").trim();

test("the hero has exactly one h1 reading the promise, with only the full stop accented", () => {
  const html = render(HeroPanel, { props: base }).html;
  expect(html.match(/<h1/g)).toHaveLength(1);
  const h1 = html.slice(html.indexOf("<h1"), html.indexOf("</h1>"));
  expect(text(h1)).toBe("Built to infer.");
  expect(h1).toContain('class="tv-hero__stop"');
  expect(h1).not.toContain("Torviello");
  // The retired template parts are gone.
  expect(html).not.toContain("tv-hero__badge");
  expect(html).not.toContain("tv-hero__rail");
  expect(html).not.toContain("tv-artwork");
});

test("copy and actions sit in their own column beside the display heading", () => {
  const html = render(HeroPanel, { props: base }).html;
  const order = [
    html.indexOf("<h1"),
    html.indexOf('class="tv-hero__aside"'),
    html.indexOf('class="tv-hero__body-copy"'),
    html.indexOf('class="tv-hero__actions"'),
    html.indexOf('class="tv-hero__trust"'),
    html.indexOf('class="tv-path'),
  ];
  expect(order.every((position) => position > -1)).toBe(true);
  for (let i = 1; i < order.length; i += 1) expect(order[i - 1]).toBeLessThan(order[i]!);
  expect(html).toContain(">Source-available</li>");
  expect(html).toContain(">Runs on your hardware</li>");
});

test("the request path lists the four stages in order with a fact and evidence each", () => {
  const html = render(HeroPanel, { props: base }).html;
  const path = html.slice(html.indexOf('class="tv-path'));
  expect(path.match(/class="tv-path__stage"/g)).toHaveLength(4);
  const names = ["Request", "Admission", "Model", "Result"].map((n) => path.indexOf(`>${n}</p>`));
  expect(names.every((p) => p > -1)).toBe(true);
  for (let i = 1; i < names.length; i += 1) expect(names[i - 1]).toBeLessThan(names[i]!);
  expect(path.match(/class="tv-path__evidence"/g)).toHaveLength(4);
  expect(path).toContain("127.0.0.1:8000");
  expect(path).toContain('<ol class="tv-path__stages"');
});

test("the path is labeled as the contract's path and its signal is decorative", () => {
  const html = render(HeroPanel, { props: base }).html;
  expect(html).toContain("as the engine contract specifies it");
  expect(html).toContain('class="tv-path__signal" aria-hidden="true"');
  expect(html).not.toContain("Documented engine session");
});

test("both actions keep destinations and pair an icon; the ghost is a safe external", () => {
  const html = render(HeroPanel, { props: base }).html;
  expect(html).toContain(`class="tv-button tv-button--primary" href="${content.primary.href}"`);
  const ghost = html.slice(html.indexOf("tv-button--ghost"), html.indexOf(">View on GitHub</a>"));
  expect(ghost).toContain('target="_blank"');
  expect(ghost).toContain('rel="noopener noreferrer"');
  expect(html.match(/class="tv-icon"/g)?.length).toBeGreaterThanOrEqual(2);
  expect(html).not.toContain('aria-label="Main"');
});

test("the hero visual sits between the promise and the path, eager and sized (LP-15)", () => {
  const html = render(HeroPanel, { props: base }).html;
  const visual = html.indexOf('class="tv-hero__visual"');
  expect(visual).toBeGreaterThan(html.indexOf("</h1>"));
  expect(visual).toBeLessThan(html.indexOf('class="tv-path'));
  const img = html.match(/<img [^>]*>/)?.[0] ?? "";
  expect(img).toContain('loading="eager"');
  expect(img).toContain('fetchpriority="high"');
  expect(img).toMatch(/ width="\d+"/);
  expect(img).toMatch(/ height="\d+"/);
  expect(img).toMatch(/ alt="[^"]{20,}"/);
  expect(html.match(/<img /g)).toHaveLength(1);
});

test("the path is attached to the visual directly above it (LP-18)", () => {
  const html = render(HeroPanel, { props: base }).html;
  const between = html.slice(html.indexOf('class="tv-hero__visual"'), html.indexOf('class="tv-path'));
  expect(html).toContain('<figure class="tv-path tv-path--attached">');
  expect(between).toContain("</figure>");
  expect(between).not.toContain("<figcaption");
});
