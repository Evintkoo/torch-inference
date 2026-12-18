// Copyright (c) 2026 Torviello.
// Image slots (ticket 0054, LP-15): intrinsic size, alt text, lazy by default.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import type { Picture as PictureData } from "../../content/types";
import Picture from "./Picture.svelte";

const picture: PictureData = {
  src: "/a.jpg",
  width: 768,
  height: 340,
  alt: "A person coding at night",
  focus: "30% 60%",
  sources: [{ type: "image/webp", srcset: "/a-sm.webp 384w, /a.webp 768w" }],
};

test("the slot renders a picture with modern sources and a sized fallback img", () => {
  const html = render(Picture, { props: { picture, sizes: "100vw" } }).html;
  expect(html).toContain('<source type="image/webp" srcset="/a-sm.webp 384w, /a.webp 768w" sizes="100vw"');
  expect(html).toContain('src="/a.jpg"');
  expect(html).toContain('width="768"');
  expect(html).toContain('height="340"');
  expect(html).toContain('alt="A person coding at night"');
  expect(html).toContain("object-position: 30% 60%");
});

test("images are lazy and async by default", () => {
  const html = render(Picture, { props: { picture, sizes: "100vw" } }).html;
  expect(html).toContain('loading="lazy"');
  expect(html).toContain('decoding="async"');
  expect(html).not.toContain("fetchpriority");
});

test("the eager variant loads at once with high priority", () => {
  const html = render(Picture, { props: { picture, sizes: "100vw", eager: true } }).html;
  expect(html).toContain('loading="eager"');
  expect(html).toContain('fetchpriority="high"');
  expect(html).not.toContain('loading="lazy"');
});
