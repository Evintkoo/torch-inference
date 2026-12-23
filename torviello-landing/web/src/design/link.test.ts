// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";

import { linkAttrs } from "@torviello/design/src/lib/link";

test("external links open in a new tab without the opener", () => {
  expect(linkAttrs(true)).toEqual({ target: "_blank", rel: "noopener noreferrer" });
});

test("internal and unspecified links carry no target or rel", () => {
  expect(linkAttrs(false)).toEqual({});
  expect(linkAttrs()).toEqual({});
});
