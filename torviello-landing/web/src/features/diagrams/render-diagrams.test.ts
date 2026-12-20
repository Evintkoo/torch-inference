// Copyright (c) 2026 Torviello.
import { Window } from "happy-dom";
import { expect, test } from "bun:test";

import { FAILED_NOTE, renderDiagrams } from "./render-diagrams";

// A private DOM, so the suite never registers globals for the other tests.
const doc = new Window().document as unknown as Document;

function page(): HTMLElement {
  const root = doc.createElement("div");
  root.innerHTML =
    '<figure class="tv-diagram"><pre class="mermaid" data-label="Flow: Flowchart diagram">flowchart LR\nA-->B</pre>' +
    '<p class="tv-diagram__note">Source</p></figure>';
  doc.body.append(root);
  return root;
}

test("a page with no diagram loads nothing", async () => {
  let loaded = 0;
  const root = doc.createElement("div");
  await renderDiagrams(root, async () => {
    loaded += 1;
    return { render: async () => ({ svg: "" }) };
  });
  expect(loaded).toBe(0);
});

test("a rendered diagram replaces the source and is an image with its label", async () => {
  const root = page();
  await renderDiagrams(root, async () => ({ render: async () => ({ svg: "<svg></svg>" }) }));
  const canvas = root.querySelector(".tv-diagram__canvas");
  expect(canvas?.getAttribute("role")).toBe("img");
  expect(canvas?.getAttribute("aria-label")).toBe("Flow: Flowchart diagram");
  expect(canvas?.querySelector("svg")).not.toBeNull();
  expect(root.querySelector("pre.mermaid")?.hasAttribute("hidden")).toBe(true);
  expect(root.querySelector(".tv-diagram__note")).toBeNull();
});

test("a render error keeps the source and says so, without logging", async () => {
  const root = page();
  const logged: unknown[] = [];
  const original = console.error;
  console.error = (...args: unknown[]) => logged.push(args);
  await renderDiagrams(root, async () => ({
    render: async () => {
      throw new Error("bad");
    },
  }));
  console.error = original;
  expect(root.querySelector(".tv-diagram__canvas")).toBeNull();
  expect(root.querySelector("pre.mermaid")?.hasAttribute("hidden")).toBe(false);
  expect(root.querySelector(".tv-diagram__note")?.textContent).toBe(FAILED_NOTE);
  expect(FAILED_NOTE).toBe("This diagram could not be rendered");
  expect(logged).toEqual([]);
});

test("a failed library load also keeps the source", async () => {
  const root = page();
  await renderDiagrams(root, async () => {
    throw new Error("offline");
  });
  expect(root.querySelector(".tv-diagram__note")?.textContent).toBe(FAILED_NOTE);
});

test("the canvas records the natural width of the diagram", async () => {
  const root = page();
  await renderDiagrams(root, async () => ({
    render: async () => ({ svg: '<svg width="852" viewBox="0 0 852 334"></svg>' }),
  }));
  const canvas = root.querySelector(".tv-diagram__canvas") as HTMLElement;
  expect(canvas.style.getPropertyValue("--natural")).toBe("852px");
});
