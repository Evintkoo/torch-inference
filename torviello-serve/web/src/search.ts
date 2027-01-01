// Copyright (c) 2026 Torviello.
// What the search lists: the screens, the models and the actions.
import type { Model } from "./api";
import { address, TABS } from "./route";

export const shortcut = (platform: string): string => (/Mac|iPhone|iPad/.test(platform) ? "⌘K" : "Ctrl K");

export interface Deeds {
  /** A model on disk is used; another is shown on the Models screen. */
  use: (model: Model) => void;
  addPhoto: () => void;
  trySample: () => void;
  addModel: () => void;
}

export function searchItems(models: readonly Model[], deeds: Deeds) {
  return [
    ...TABS.map((t) => ({ id: t.id, label: t.label, group: "Screens", keywords: t.words, run: () => void (location.hash = address(t.id)) })),
    ...models.map((m) => ({
      id: `model-${m.id}`,
      label: m.name,
      group: "Models",
      keywords: `use recognise recognize ${
        m.task === "detection" ? "detect detector detection find objects boxes" : "classify classifier classification name labels"
      } ${m.description}`,
      run: () => deeds.use(m),
    })),
    { id: "photo", label: "Add a photo", group: "Actions", keywords: "upload open image picture file", run: deeds.addPhoto },
    { id: "sample", label: "Try a sample photo", group: "Actions", keywords: "example demo image", run: deeds.trySample },
    { id: "add", label: "Add your own model", group: "Actions", keywords: "import upload onnx file", run: deeds.addModel },
  ];
}
