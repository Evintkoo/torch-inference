// Copyright (c) 2026 Torviello.
// TD-05: the commercial page prepares a draft locally and sends nothing.
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { render } from "svelte/server";

import { deployments, inquiry, targets } from "../content/home";
import { contents, terms } from "../content/commercial";
import CommercialPage from "./CommercialPage.svelte";

const html = render(CommercialPage, { props: {} }).html;

test("it offers both choices and states that nothing is sent", () => {
  expect(html.match(/<h1/g)).toHaveLength(1);
  expect(html.match(/<select/g)).toHaveLength(2);
  expect(html).toContain("nothing is sent");
  expect(html).not.toContain("<form");
  expect(html).toContain("../docs/commercial-license.html");
});

test("the draft names the chosen deployment and platform", () => {
  expect(inquiry(deployments[1], targets[2])).toContain("Hosted inference service on Windows · x86-64");
});

test("its same-site links climb to the root", () => {
  expect(html).toContain('href="../benchmark/"');
  expect(html).toContain('href="../docs/INSTALL.html"');
});

test("the contents lead to every section of the page, in order", () => {
  const ids = [...html.matchAll(/<section[^>]* id="([^"]+)"/g)].map((m) => m[1]);
  expect(contents.map((c) => c.id)).toEqual(ids as string[]);
  for (const c of contents) expect(html).toContain(`href="#${c.id}"`);
});

test("every clause it cites exists in the license, and the page says the license decides", () => {
  const license = readFileSync(join(import.meta.dir, "../../../../LICENSE"), "utf8");
  for (const row of terms.flatMap((t) => t.rows).filter((r) => /^\d/.test(r.clause)))
    expect({ clause: row.clause, found: license.includes(`**${row.clause}**`) || license.includes(`## ${row.clause}. `) }).toEqual({ clause: row.clause, found: true });
  expect(license).toContain("within 32 days");
  expect(html).toContain("The license text decides");
});
