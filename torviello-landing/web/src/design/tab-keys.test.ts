// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";

import { nextView } from "@torviello/design/src/lib/tab-keys";

test("arrow keys wrap, Home and End jump, other keys do nothing", () => {
  const ids = ["plain", "technical"];
  expect(nextView(ids, "plain", "ArrowRight")).toBe("technical");
  expect(nextView(ids, "technical", "ArrowRight")).toBe("plain");
  expect(nextView(ids, "plain", "ArrowLeft")).toBe("technical");
  expect(nextView(ids, "technical", "Home")).toBe("plain");
  expect(nextView(ids, "plain", "End")).toBe("technical");
  expect(nextView(ids, "plain", "Enter")).toBeNull();
});
