// Copyright (c) 2026 Torviello.
import { expect, test } from "bun:test";

import { diagramLabel } from "./diagram-label";

test("the label names the diagram kind from the first line", () => {
  expect(diagramLabel("flowchart LR\n  A --> B")).toBe("Flowchart diagram");
  expect(diagramLabel("graph TD\n  A --> B")).toBe("Flowchart diagram");
  expect(diagramLabel("sequenceDiagram\n  A->>B: hi")).toBe("Sequence diagram");
  expect(diagramLabel("stateDiagram-v2\n  [*] --> A")).toBe("State diagram");
  expect(diagramLabel("classDiagram\n  A <|-- B")).toBe("Class diagram");
  expect(diagramLabel("erDiagram\n  A ||--o{ B : has")).toBe("Entity-relationship diagram");
  expect(diagramLabel("gantt\n  title x")).toBe("Diagram");
});

test("a front-matter title wins, then the caption, over the kind alone", () => {
  expect(diagramLabel("---\ntitle: Request path\n---\nflowchart LR\n  A --> B")).toBe("Request path: flowchart diagram");
  expect(diagramLabel("flowchart LR\n  A --> B", "System context")).toBe("System context: flowchart diagram");
});

test("init directives and comments before the kind are skipped", () => {
  expect(diagramLabel('%%{init: {"theme":"dark"}}%%\n%% note\nsequenceDiagram\n  A->>B: x')).toBe("Sequence diagram");
});

test("an empty source still gives a label", () => {
  expect(diagramLabel("")).toBe("Diagram");
});
