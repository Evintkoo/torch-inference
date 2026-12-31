// Copyright (c) 2026 Torviello.
// What each setting changes, in words. The ranges come from Serve.
import type { SettingName, Settings } from "./api";

export interface Field {
  name: SettingName;
  label: string;
  about: string;
}

export const FIELDS: readonly Field[] = [
  { name: "model_dir", label: "Model folder", about: "Where models are kept. Changing it moves no files: move them yourself, or download or add them again." },
  { name: "port", label: "Port", about: "The number at the end of this page's address. A new one is used once Torviello Serve itself is started again." },
  { name: "neural_engine", label: "Neural Engine", about: "Used by models that name what is in a photo, not by detectors; their scores can differ slightly from the processor's. A model may still stay on the processor. Off, the processor does all the work." },
  { name: "sessions", label: "Sessions", about: "How many requests one model answers at the same time; each session keeps its own copy in memory. 0 lets the engine choose." },
  { name: "threads", label: "Threads", about: "Processor threads used for one answer. More can be quicker and leaves less for other programs. 0 lets the engine choose." },
  { name: "max_upload_mb", label: "Largest upload, in MB", about: "A larger photo or other request is refused. A model file you add may be up to 1,024 MB." },
  { name: "max_loaded_models", label: "Loaded models at most", about: "Loading one more than this is refused until one is unloaded. 0 means no limit." },
];

export const labelOf = (name: string): string => FIELDS.find((f) => f.name === name)?.label ?? name;

/** The settings whose value differs between the two. */
export const differs = (a: Settings, b: Settings): SettingName[] => FIELDS.map((f) => f.name).filter((name) => a[name] !== b[name]);

export const addressOf = (port: number): string => `http://127.0.0.1:${port}`;
