// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";

import { visible } from "@torviello/design/src/lib/visible";

test("what would act or hide is written so that it can be read", () => {
  expect(visible("\u001b[31mred\u001b[0m\r\nnext\u0000")).toBe("␛[31mred␛[0m␍␊next␀");
  expect(visible("a\u202egpj.exe\u200f\u009b2J\ufeff")).toBe("a[U+202E]gpj.exe[U+200F][U+009B]2J[U+FEFF]");
  expect(visible("tab\tand é, 漢, שלום <script>")).toBe("tab\tand é, 漢, שלום <script>");
});
