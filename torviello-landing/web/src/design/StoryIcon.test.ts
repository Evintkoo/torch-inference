// Copyright (c) 2026 Torviello.
// LP-17 story: three decorative rule icons drawn as inline SVG.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import StoryIcon from "@torviello/design/src/ui/atoms/StoryIcon.svelte";

test("each icon is a decorative svg using currentColor", () => {
  for (const name of ["computer", "check", "repeat"] as const) {
    const html = render(StoryIcon, { props: { name } }).html;
    expect(html).toContain("<svg");
    expect(html).toContain('aria-hidden="true"');
    expect(html).toContain("currentColor");
    expect(html).toContain(`data-icon="${name}"`);
  }
});
