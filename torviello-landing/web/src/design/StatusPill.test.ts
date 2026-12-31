// Copyright (c) 2026 Torviello.
// T-DSN-1: a state never shows by colour alone. The page announces a change,
// so that it is said once, and the pill does not.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import StatusPill from "@torviello/design/src/ui/molecules/StatusPill.svelte";

const states = ["ok", "busy", "warn", "bad", "off"] as const;

test("each state is text with its own shape; the page announces, not the pill", () => {
  const shapes = states.map((state) => {
    const html = render(StatusPill, { props: { state, label: "Engine" } }).html;
    expect(html).not.toContain('role="status"');
    expect(html).toContain(`data-state="${state}"`);
    expect(html).toContain(">Engine<");
    expect(html).toContain('aria-hidden="true"');
    return /<path[^>]* d="([^"]+)"/.exec(html)![1];
  });
  expect(new Set(shapes).size).toBe(states.length);
});
