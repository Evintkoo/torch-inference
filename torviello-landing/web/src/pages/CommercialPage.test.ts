// Copyright (c) 2026 Torviello.
// TD-05: the commercial page prepares a draft locally and sends nothing.
import { expect, test } from "bun:test";
import { render } from "svelte/server";

import { deployments, inquiry, targets } from "../content/home";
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
