// Copyright (c) 2026 Torviello.
// Sheet M1 + functional design F-01, F-03, F-08.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import NavBar from "@torviello/design/src/ui/organisms/NavBar.svelte";

const links = [
  { label: "Product", href: "#product" },
  { label: "Use Cases", href: "#use-cases" },
  { label: "Docs", href: "https://github.com/Evintkoo/torch-inference/tree/main/torviello-docs", external: true },
  { label: "Community", href: "#community" },
];

const base = {
  links,
  installHref: "./docs/INSTALL.html",
};

test("navbar emits the nav landmark with the links in fixed order", () => {
  const html = render(NavBar, { props: base }).html;
  expect(html).toContain('aria-label="Main"');
  const order =
    html.indexOf(">Product</a>") > -1 &&
    html.indexOf(">Product</a>") < html.indexOf(">Use Cases</a>") &&
    html.indexOf(">Use Cases</a>") < html.indexOf(">Docs</a>") &&
    html.indexOf(">Docs</a>") < html.indexOf(">Community</a>");
  expect(order).toBe(true);
});

test("navbar marks a current section with aria-current", () => {
  const html = render(NavBar, {
    props: { ...base, currentHref: "#use-cases" },
  }).html;
  const useCases = html.slice(html.indexOf("#use-cases") - 200, html.indexOf("#use-cases") + 200);
  expect(useCases).toContain('aria-current="true"');
});

test("navbar docs link opens the documentation site safely in a new tab", () => {
  const html = render(NavBar, { props: base }).html;
  const docs = html.slice(
    Math.max(0, html.indexOf("https://github.com/Evintkoo/torch-inference/tree/main/torviello-docs") - 200),
    html.indexOf("https://github.com/Evintkoo/torch-inference/tree/main/torviello-docs") + 140
  );
  expect(docs).toContain('target="_blank"');
  expect(docs).toContain('rel="noopener noreferrer"');
});

test("navbar offers the install guide as its one action", () => {
  const html = render(NavBar, { props: base }).html;
  expect(html.match(/class="tv-navbar__install/g)).toHaveLength(1);
  expect(html).toContain('href="./docs/INSTALL.html"');
  expect(html).toContain(">Install engine</a>");
});

test("navbar renders the menu button closed by default with aria-expanded", () => {
  const html = render(NavBar, { props: base }).html;
  expect(html).toContain('aria-expanded="false"');
  expect(html).toContain('aria-controls="tv-navbar-links"');
  expect(html).toContain('data-menu="closed"');
});

test("navbar menu button opens the link list state", () => {
  const html = render(NavBar, { props: { ...base, defaultMenuOpen: true } }).html;
  expect(html).toContain('aria-expanded="true"');
  expect(html).toContain('data-menu="open"');
});

test("navbar brand renders the A5 logo lockup as the home link", () => {
  const html = render(NavBar, { props: base }).html;
  expect(html).toContain('href="#top" aria-label="Torviello home"');
  expect(html).toContain('class="tv-logo__mark"');
  expect(html).toContain('aria-hidden="true"');
  expect(html).toContain(">torviello</span>");
});
