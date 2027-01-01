// Copyright (c) 2026 Torviello.
// Serve's calls, as written in ../../contracts/serve-api.md, and the engine
// routes it forwards (torviello-engine/contracts/openapi.yaml).

import * as shapes from "./shapes";

export type Task = "classification" | "detection";
export type ModelState = "absent" | "downloading" | "ready" | "loading" | "loaded" | "failed";

export interface Model {
  id: string;
  name: string;
  task: Task;
  description: string;
  source: "catalog" | "user";
  size_bytes: number | null;
  licence: { name: string; url: string; note: string | null } | null;
  memory_bytes: number | null;
  speed_ms: number | null;
  measured_on: string | null;
  recommended: boolean;
  state: ModelState;
  downloaded_bytes: number | null;
  error: string | null;
  /** What kind of failure, when `state` is failed; an older Serve does not say. */
  failure?: "download" | "load" | "file" | null;
  /** What a loaded model runs on; an older Serve does not say. */
  runs_on?: string | null;
}

export interface Status {
  serve_version: string;
  port: number;
  serve_started_at: number;
  engine: {
    state: "starting" | "running" | "restarting" | "stopped";
    version: string | null;
    device: string | null;
    memory_bytes: number | null;
    started_at: number | null;
    reason: string | null;
  };
}

export interface ModelList {
  models: Model[];
  disk_free_bytes: number | null;
  computer_memory_bytes: number | null;
  /** What the system says can be used now. */
  available_memory_bytes: number | null;
}

export interface Prediction {
  label: string;
  score: number;
}

export interface Detection {
  class_id: number;
  label: string;
  confidence: number;
  box: { x: number; y: number; width: number; height: number };
}

/** One answered classify or detect, from any program. Never its content. */
export interface RequestEntry {
  seq: number;
  at: number;
  /** Both are null for a request Serve refused before the engine read it. */
  request_id: string | null;
  model: string | null;
  task: Task;
  ms: number | null;
  error: string | null;
}

export interface ActivityPoint {
  at: number;
  rps: number | null;
  p50_ms: number | null;
  p99_ms: number | null;
  errors: number | null;
  memory_bytes: number | null;
  queue: number | null;
}

export interface Activity {
  now: number;
  points: ActivityPoint[];
  models: { id: string; requests: number; errors: number; p50_ms: number | null; p99_ms: number | null }[];
}

export type Level = "error" | "warn" | "info" | "debug";

export interface LogLine {
  seq: number;
  at: number;
  level: Level;
  /** Null for a line the engine wrote without one. */
  event: string | null;
  model: string | null;
  text: string;
}

export interface Settings {
  model_dir: string;
  port: number;
  /** Null where the computer has none. */
  neural_engine: boolean | null;
  sessions: number;
  threads: number;
  max_upload_mb: number;
  max_loaded_models: number;
}

export type SettingName = keyof Settings;

export interface SettingsAnswer {
  /** Serve was started with `--port`, which stands in place of the saved one; an older Serve does not say. */
  port_given?: boolean;
  /** The saved port another program had at the start, so that this page is at `active.port`. */
  port_taken?: number | null;
  settings: Settings;
  /** What is in use; a difference means a restart is needed. */
  active: Settings;
  limits: Partial<Record<SettingName, { min: number; max: number }>>;
}

/** A refusal whose message is meant to be shown as text. */
export class ApiError extends Error {
  constructor(
    message: string,
    readonly requestId: string | null = null,
    readonly status: number | null = null,
    /** What is wrong with each field, by its name. */
    readonly fields: Record<string, string> = {},
  ) {
    super(message);
  }
}

/** A call whose answer did not come: what it did is not known. */
export class Unanswered extends ApiError {}

/** What is left to say of such a call once Serve answers again. */
export const UNSURE = "The connection was lost, so it is not known whether this was done.";

/** A call that found Serve gone; what it says is true only until Serve answers. */
export class Lost extends ApiError {}

export const AWAY = "Nothing new can be shown until Torviello Serve answers.";

/** What a screen says when it could not fetch what it shows. */
export const readFailure = (error: unknown): string =>
  error instanceof ApiError && error.status === null ? AWAY : (error as Error).message;

const UNREADABLE = "Serve sent an answer this page cannot read.";
const LATE = "Serve did not answer in time.";
const SILENT = "Serve did not answer in time, so it is not known whether this was done.";

interface Asked {
  method?: string;
  body?: FormData | string;
  /** Gives up after the page's patience: for calls that answer at once. */
  quick?: boolean;
  /** Ends the wait when the person says so. */
  signal?: AbortSignal;
}

export type Api = ReturnType<typeof createApi>;

/** `patience` is how long an answer that should come at once is waited for. */
export function createApi(base = "", patience = 30_000) {
  async function call<T>(path: string, { method = "GET", body, quick, signal }: Asked, use: (response: Response) => Promise<T>): Promise<T> {
    const control = new AbortController();
    let late = false;
    const timer = quick ? setTimeout(() => ((late = true), control.abort()), patience) : undefined;
    signal?.addEventListener("abort", () => control.abort());
    const gone = () =>
      late ? new Unanswered(method === "GET" ? LATE : SILENT) : signal?.aborted ? new Unanswered("Stopped waiting.") : new Lost("Torviello Serve is not answering.");
    try {
      const headers = typeof body === "string" ? { "content-type": "application/json" } : undefined;
      const response = await fetch(base + path, { method, body, headers, signal: control.signal }).catch(() => {
        throw gone();
      });
      if (response.ok) return await use(response);
      const { why, requestId, fields } = shapes.refusal(await response.json().catch(() => null));
      throw new ApiError(why || `The request failed with status ${response.status}.`, requestId, response.status, fields);
    } finally {
      clearTimeout(timer);
    }
  }

  /** Reads an answer, and refuses one that is not of the shape the contract gives. */
  function read<T>(path: string, fits: shapes.Fits, asked: Asked = { quick: true }): Promise<T> {
    return call(path, asked, async (response) => {
      const answer = await response.json().catch(() => null);
      if (!fits(answer)) throw new ApiError(UNREADABLE, null, response.status);
      return answer as T;
    });
  }
  const send = (path: string, asked: Asked = {}): Promise<void> => call(path, { method: "POST", ...asked }, async () => {});
  const onModel = (id: string, action: string) => `/engine/models/${encodeURIComponent(id)}/${action}`;

  function infer<T>(route: string, field: string, fits: shapes.Fits, model: string, picture: File, signal?: AbortSignal) {
    const form = new FormData();
    form.set(field, picture, picture.name);
    form.set("model_id", model);
    return read<{ data: T; meta: { latency_ms: number; request_id: string } }>(route, fits, { method: "POST", body: form, signal });
  }

  return {
    patience,
    status: () => read<Status>("/api/status", shapes.status),
    models: () => read<ModelList>("/api/models", shapes.models),
    requests: (after: number | null) =>
      read<{ requests: RequestEntry[]; next: number }>(`/api/requests?limit=200${after === null ? "" : `&after=${after}`}`, shapes.requests),
    activity: (model: string) => read<Activity>(`/api/activity?minutes=60&model=${encodeURIComponent(model)}`, shapes.activity),
    logs: (after: number | null, level: Level, model: string) =>
      read<{ lines: LogLine[]; next: number }>(
        `/api/logs?${new URLSearchParams({ ...(after === null ? {} : { after: String(after) }), level, model })}`,
        shapes.logs,
      ),
    settings: () => read<SettingsAnswer>("/api/settings", shapes.settings),
    saveSettings: (settings: Settings) =>
      read<SettingsAnswer>("/api/settings", shapes.settings, { method: "PUT", body: JSON.stringify(settings), quick: true }),
    restartEngine: () => send("/api/engine/restart", { quick: true }),
    // No body: the page does not know where a catalog file comes from.
    download: (id: string) => send(onModel(id, "download"), { quick: true }),
    cancelDownload: (id: string) => send(onModel(id, "download"), { method: "DELETE", quick: true }),
    load: (id: string, signal?: AbortSignal) => send(onModel(id, "load"), { signal }),
    unload: (id: string, signal?: AbortSignal) => send(onModel(id, "unload"), { signal }),
    remove: (id: string, signal?: AbortSignal) => send(`/engine/api/v1/models/${encodeURIComponent(id)}`, { method: "DELETE", signal }),
    importModel: (form: FormData) => read<Model>("/api/models/import", shapes.model, { method: "POST", body: form }),
    async classify(model: string, picture: File, signal?: AbortSignal) {
      const { data, meta } = await infer<{ predictions: Prediction[] }[]>("/engine/classify", "images", shapes.classified, model, picture, signal);
      return { predictions: data[0]?.predictions ?? [], latency_ms: meta.latency_ms, request_id: meta.request_id };
    },
    async detect(model: string, picture: File, signal?: AbortSignal) {
      const { data, meta } = await infer<{ detections: Detection[] }>("/engine/detect", "image", shapes.detected, model, picture, signal);
      return { detections: data.detections, latency_ms: meta.latency_ms, request_id: meta.request_id };
    },
  };
}
