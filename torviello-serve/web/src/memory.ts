// Copyright (c) 2026 Torviello.
// What uses the computer's memory. The engine's number is its whole process, so
// its own use is that less the loaded models.
import type { Model } from "./api";

export function memoryParts(models: readonly Model[], engine: number | null, selected: Model | null) {
  const loaded = models.filter((m) => m.state === "loaded");
  const inModels = loaded.every((m) => m.memory_bytes !== null) ? loaded.reduce((all, m) => all + m.memory_bytes!, 0) : null;
  const itself = engine !== null && inModels !== null && engine > inModels ? engine - inModels : null;
  return [
    { id: "engine", name: "Engine", bytes: itself, kind: "engine" as const },
    ...loaded.map((m) => ({ id: m.id, name: m.name, bytes: m.memory_bytes, kind: "loaded" as const })),
    ...(selected && selected.state !== "loaded" ? [{ id: selected.id, name: selected.name, bytes: selected.memory_bytes, kind: "add" as const }] : []),
  ];
}

export const memoryLeft = (computer: number | null, engine: number | null): number | null =>
  computer === null || engine === null ? null : Math.max(0, computer - engine);
