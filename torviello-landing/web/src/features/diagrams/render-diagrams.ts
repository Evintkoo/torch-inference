// Copyright (c) 2026 Torviello.
// Draws the build's `figure.tv-diagram` blocks. The Mermaid library is loaded
// by dynamic import, and only when the page has a diagram. Each figure is
// rendered once. Any failure leaves the readable source in place with a plain
// note, and logs nothing.
import { mermaidConfig, readTokens } from "../../lib/mermaid-theme";

export const FAILED_NOTE = "This diagram could not be rendered";

export interface DiagramEngine {
  render(id: string, source: string): Promise<{ svg: string }>;
}

export type LoadEngine = () => Promise<DiagramEngine>;

/** The real engine: the Mermaid chunk, themed from the live token values. */
export const loadMermaid: LoadEngine = async () => {
  const { default: mermaid } = await import("mermaid");
  const style = getComputedStyle(document.documentElement);
  mermaid.initialize(mermaidConfig(readTokens((name) => style.getPropertyValue(name))));
  return mermaid;
};

function fail(figure: Element, pre: Element): void {
  pre.removeAttribute("hidden");
  const note = figure.querySelector(".tv-diagram__note");
  if (note) note.textContent = FAILED_NOTE;
}

export async function renderDiagrams(root: Element, load: LoadEngine = loadMermaid): Promise<void> {
  const figures = [...root.querySelectorAll("figure.tv-diagram")];
  if (figures.length === 0) return;
  const failAll = (): void => {
    for (const figure of figures) {
      const pre = figure.querySelector("pre.mermaid");
      if (pre) fail(figure, pre);
    }
  };
  let engine: DiagramEngine;
  try {
    engine = await load();
  } catch {
    failAll();
    return;
  }
  let n = 0;
  for (const figure of figures) {
    const pre = figure.querySelector("pre.mermaid");
    if (!pre || figure.querySelector(".tv-diagram__canvas")) continue;
    const id = `tv-diagram-${(n += 1)}`;
    try {
      const { svg } = await engine.render(id, pre.textContent ?? "");
      const canvas = root.ownerDocument.createElement("div");
      canvas.className = "tv-diagram__canvas";
      canvas.setAttribute("role", "img");
      canvas.setAttribute("aria-label", pre.getAttribute("data-label") ?? "Diagram");
      canvas.innerHTML = svg;
      // The natural width, so the stylesheet never scales a small diagram up and never
      // squeezes a wide one below a readable size.
      const natural = /<svg[^>]*\swidth="([\d.]+)"/.exec(svg)?.[1];
      if (natural) canvas.style.setProperty("--natural", `${natural}px`);
      pre.setAttribute("hidden", "");
      pre.before(canvas);
      figure.querySelector(".tv-diagram__note")?.remove();
    } catch {
      // Mermaid leaves its error graphic in the body on a bad diagram.
      root.ownerDocument.getElementById(`d${id}`)?.remove();
      fail(figure, pre);
    }
  }
}
