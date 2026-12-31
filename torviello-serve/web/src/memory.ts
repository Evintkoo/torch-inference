// Copyright (c) 2026 Torviello.
// What uses the computer's memory. There is one total, the engine's whole
// process as it is now. A model's figure is what was measured when it was
// loaded, and the system can have packed some of that away since.
import type { Model } from "./api";

export function memoryParts(models: readonly Model[], engine: number | null, selected: Model | null) {
  const loaded = models.filter((m) => m.state === "loaded");
  const measured = loaded.reduce((all, m) => all + (m.memory_bytes ?? 0), 0);
  // figures that add up to more than the total are drawn inside it
  const scale = engine !== null && measured > engine ? engine / measured : 1;
  const unmeasured = loaded.some((m) => m.memory_bytes === null);
  const rest = engine === null ? 0 : engine - measured;
  return [
    ...(rest > 0 ? [{ id: "engine", name: unmeasured ? "Engine and the rest" : "Engine", bytes: rest, kind: "engine" as const }] : []),
    ...loaded.map((m) => ({
      id: `model:${m.id}`, name: m.name, bytes: m.memory_bytes, kind: "loaded" as const,
      drawn: m.memory_bytes === null ? undefined : m.memory_bytes * scale, note: "when loaded", missing: "not measured",
    })),
    ...(selected && selected.state !== "loaded" ? [{ id: `model:${selected.id}`, name: selected.name, bytes: selected.memory_bytes, kind: "add" as const }] : []),
  ];
}
