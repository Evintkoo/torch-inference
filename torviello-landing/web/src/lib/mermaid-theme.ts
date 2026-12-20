// Copyright (c) 2026 Torviello.
// The Mermaid theme, derived from the brand tokens (tokens.css) and nothing
// else. Pure: the browser passes in the computed token values, the tests pass
// in the values parsed from the stylesheet. Mermaid's colour maths needs
// opaque colours, so translucent surfaces are blended over the page base.
// Orange marks the accent (start state, activations, `accent` class), teal the
// secondary (notes, `secondary` class); everything else is neutral.

export const TOKEN_NAMES = [
  "--tv-surface-base",
  "--tv-surface-raised",
  "--tv-surface-elevated",
  "--tv-border-glass",
  "--tv-text-primary",
  "--tv-text-muted",
  "--tv-action-primary",
  "--tv-accent-secondary",
  "--tv-font-sans",
] as const;

export type Tokens = Record<(typeof TOKEN_NAMES)[number], string>;

export interface Rgba {
  r: number;
  g: number;
  b: number;
  a: number;
}

export function readTokens(get: (name: string) => string): Tokens {
  return Object.fromEntries(TOKEN_NAMES.map((name) => [name, get(name).trim()])) as Tokens;
}

export function parseColor(value: string): Rgba {
  const text = value.trim();
  const hex = /^#([0-9a-f]{6})$/i.exec(text);
  if (hex) {
    const n = parseInt(hex[1]!, 16);
    return { r: (n >> 16) & 255, g: (n >> 8) & 255, b: n & 255, a: 1 };
  }
  const rgb = /^rgba?\(\s*(\d+)[,\s]+(\d+)[,\s]+(\d+)(?:[,\s/]+([\d.]+))?\s*\)$/i.exec(text);
  if (rgb) return { r: +rgb[1]!, g: +rgb[2]!, b: +rgb[3]!, a: rgb[4] === undefined ? 1 : +rgb[4] };
  throw new Error(`mermaid-theme: cannot read colour "${value}"`);
}

const hex2 = (n: number): string => Math.round(n).toString(16).padStart(2, "0");

/** The opaque hex of `top` laid over `base`. */
export function blend(top: string, base: string): string {
  const t = parseColor(top);
  const b = parseColor(base);
  const mix = (x: number, y: number): number => x * t.a + y * (1 - t.a);
  return `#${hex2(mix(t.r, b.r))}${hex2(mix(t.g, b.g))}${hex2(mix(t.b, b.b))}`;
}

export function mermaidThemeVariables(t: Tokens): Record<string, string> {
  const base = t["--tv-surface-base"];
  const node = blend(t["--tv-surface-raised"], base);
  const note = blend(t["--tv-surface-elevated"], base);
  const border = blend(t["--tv-border-glass"], node);
  const text = blend(t["--tv-text-primary"], base);
  const line = blend(t["--tv-text-muted"], base);
  const orange = blend(t["--tv-action-primary"], base);
  const teal = blend(t["--tv-accent-secondary"], base);
  return {
    background: "transparent",
    fontFamily: t["--tv-font-sans"],
    fontSize: "14px",
    textColor: text,
    primaryColor: node,
    primaryTextColor: text,
    primaryBorderColor: border,
    secondaryColor: note,
    secondaryTextColor: text,
    secondaryBorderColor: border,
    tertiaryColor: note,
    tertiaryTextColor: text,
    tertiaryBorderColor: border,
    mainBkg: node,
    nodeBorder: border,
    nodeTextColor: text,
    lineColor: line,
    arrowheadColor: line,
    edgeLabelBackground: base,
    clusterBkg: "transparent",
    clusterBorder: border,
    titleColor: text,
    noteBkgColor: note,
    noteTextColor: text,
    noteBorderColor: teal,
    actorBkg: node,
    actorBorder: border,
    actorTextColor: text,
    actorLineColor: line,
    signalColor: line,
    signalTextColor: text,
    labelBoxBkgColor: note,
    labelBoxBorderColor: border,
    labelTextColor: text,
    loopTextColor: text,
    activationBkgColor: note,
    activationBorderColor: orange,
    sequenceNumberColor: orange,
    stateBkg: node,
    stateLabelColor: text,
    labelColor: text,
    transitionColor: line,
    transitionLabelColor: text,
    specialStateColor: orange,
    classText: text,
    attributeBackgroundColorOdd: node,
    attributeBackgroundColorEven: note,
    errorBkgColor: node,
    errorTextColor: text,
  };
}

/** Extra rules scoped to one diagram: corner radius, line weight, the two accents. */
export function mermaidThemeCss(t: Tokens): string {
  const base = t["--tv-surface-base"];
  const orange = blend(t["--tv-action-primary"], base);
  const teal = blend(t["--tv-accent-secondary"], base);
  return [
    ".node rect, .cluster rect, .actor, .labelBox, .note, .statediagram-state rect, .classBox rect { rx: 8px; ry: 8px; }",
    ".flowchart-link, .messageLine0, .messageLine1, .transition, .relation { stroke-width: 1.5px; }",
    ".edgeLabel, .edgeLabel p, .edgeLabel span { background-color: transparent; }",
    `.node.accent rect, .node.accent polygon, .node.accent circle, .node.accent path, .accent > rect { stroke: ${orange}; stroke-width: 2px; }`,
    `.node.secondary rect, .node.secondary polygon, .node.secondary circle, .node.secondary path, .secondary > rect { stroke: ${teal}; stroke-width: 2px; }`,
  ].join("\n");
}

export function mermaidConfig(t: Tokens) {
  // useMaxWidth is off everywhere: a diagram keeps its natural size (so its
  // text stays 14px) and a wide one scrolls inside its figure.
  const natural = { useMaxWidth: false };
  return {
    startOnLoad: false,
    theme: "base" as const,
    securityLevel: "strict" as const,
    logLevel: "fatal" as const,
    fontFamily: t["--tv-font-sans"],
    themeVariables: mermaidThemeVariables(t),
    themeCSS: mermaidThemeCss(t),
    flowchart: { ...natural, curve: "basis" as const, padding: 12, nodeSpacing: 40, rankSpacing: 48 },
    sequence: { ...natural },
    state: { ...natural },
    class: { ...natural },
    er: { ...natural },
  };
}
