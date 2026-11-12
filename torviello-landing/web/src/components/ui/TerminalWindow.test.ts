// Copyright (c) 2026 Torviello.
// The shared window chrome: three decorative dots, a note, an optional action.
import { expect, test } from "bun:test";
import { createRawSnippet } from "svelte";
import { render } from "svelte/server";

import TerminalWindow from "./TerminalWindow.svelte";

const children = createRawSnippet(() => ({ render: () => "<p>body</p>" }));
const actions = createRawSnippet(() => ({ render: () => "<button>act</button>" }));

test("the window renders three decorative dots, the note, and its body", () => {
  const html = render(TerminalWindow, { props: { note: "Documented engine session", children } }).html;
  expect(html.match(/class="tv-terminal-card__dot"/g)).toHaveLength(3);
  expect(html).toContain('class="tv-terminal-card__dots" aria-hidden="true"');
  expect(html).toContain(">Documented engine session</p>");
  expect(html).toContain("<p>body</p>");
  expect(html).not.toContain("<button");
});

test("the tone selects the halo and the actions slot renders in the chrome", () => {
  const html = render(TerminalWindow, { props: { note: "n", tone: "teal", actions, children } }).html;
  expect(html).toContain('data-tone="teal"');
  expect(html.indexOf("<button>act</button>")).toBeLessThan(html.indexOf("<p>body</p>"));
});
