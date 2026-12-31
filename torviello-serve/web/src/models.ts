// Copyright (c) 2026 Torviello.
// What can be done with a model, and how a user's model is prepared.
import type { Model, ModelState } from "./api";

export type Action = "download" | "cancel" | "load" | "unload" | "delete" | "try" | "retry";

const ACTIONS: Record<ModelState, readonly Action[]> = {
  absent: ["download"],
  downloading: ["cancel"],
  ready: ["load", "delete"],
  loading: [],
  loaded: ["try", "unload"],
  failed: ["retry"],
};

export const actionsFor = (state: ModelState): readonly Action[] => ACTIONS[state];

export const onDisk = (models: readonly Model[]): Model[] =>
  models.filter((m) => m.state === "ready" || m.state === "loading" || m.state === "loaded");

export const recommended = (models: readonly Model[], task: Model["task"]): Model | null =>
  models.find((m) => m.recommended && m.task === task) ?? null;

/** The model the first start offers; null once any model is on disk. */
export const firstOffer = (models: readonly Model[]): Model | null =>
  onDisk(models).length > 0 ? null : recommended(models, "classification");

export const isBusy = (models: readonly Model[]): boolean =>
  models.some((m) => m.state === "downloading" || m.state === "loading");

export const PRESETS = [
  { value: "imagenet", label: "ImageNet classifier" },
  { value: "detr", label: "D-FINE or RT-DETR detector" },
  { value: "none", label: "none" },
] as const;

export type Preset = (typeof PRESETS)[number]["value"];

/** The `preparation` answer of /api/models/import for a preset and input side. */
export function preparation(preset: string, size: number) {
  const imagenet = preset === "imagenet";
  return {
    // the usual crop of these classifiers: 224 out of a 256 short side
    resize_shorter: imagenet ? Math.round((size * 256) / 224) : 0,
    resize_filter: imagenet ? "bicubic" : "triangle",
    image_mean: imagenet ? [0.485, 0.456, 0.406] : [],
    image_std: imagenet ? [0.229, 0.224, 0.225] : [],
    detector_output: preset === "detr" ? "detr" : null,
  };
}
