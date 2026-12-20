// Copyright (c) 2026 Torviello.
// The accessible name of a diagram, derived from its Mermaid source. Pure, so
// the build (which writes it into the page) and the tests share one answer.

const KINDS: ReadonlyArray<readonly [RegExp, string]> = [
  [/^(flowchart|graph)\b/, "Flowchart diagram"],
  [/^sequenceDiagram\b/, "Sequence diagram"],
  [/^stateDiagram/, "State diagram"],
  [/^classDiagram/, "Class diagram"],
  [/^erDiagram\b/, "Entity-relationship diagram"],
];

/** The lines of the source with front matter, init directives and comments removed. */
function bodyLines(source: string): { title: string; lines: string[] } {
  let text = source.replace(/\r\n?/g, "\n").trim();
  let title = "";
  const front = /^---\n([\s\S]*?)\n---\n?/.exec(text);
  if (front) {
    title = /^title:\s*(.+)$/m.exec(front[1]!)?.[1]?.trim().replace(/^["']|["']$/g, "") ?? "";
    text = text.slice(front[0].length);
  }
  const lines = text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "" && !line.startsWith("%%"));
  return { title, lines };
}

/** "<title or caption>: <kind>" when there is a title or caption, else the kind alone. */
export function diagramLabel(source: string, caption = ""): string {
  const { title, lines } = bodyLines(source);
  const first = lines[0] ?? "";
  const kind = KINDS.find(([pattern]) => pattern.test(first))?.[1] ?? "Diagram";
  const name = title || caption;
  if (!name) return kind;
  return `${name}: ${kind.charAt(0).toLowerCase()}${kind.slice(1)}`;
}
