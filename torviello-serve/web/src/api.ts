// Copyright (c) 2026 Torviello.
// Serve's calls, as written in ../../contracts/serve-api.md, and the engine
// routes it forwards (torviello-engine/contracts/openapi.yaml).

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
  request_id: string;
  model: string;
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
  event: string;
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

/** What a screen says when it could not fetch what it shows. */
export const readFailure = (error: unknown): string =>
  error instanceof ApiError && error.status === null ? "Nothing new can be shown until Torviello Serve answers." : (error as Error).message;

const UNREADABLE = "Serve sent an answer this page cannot read. It asks again by itself.";

export type Api = ReturnType<typeof createApi>;

export function createApi(base = "") {
  async function call(path: string, method = "GET", body?: FormData | string): Promise<Response> {
    const headers = typeof body === "string" ? { "content-type": "application/json" } : undefined;
    const response = await fetch(base + path, { method, body, headers }).catch(() => {
      throw new ApiError("Torviello Serve is not answering.");
    });
    if (response.ok) return response;
    const problem = (await response.json().catch(() => null)) as
      | { detail?: string; title?: string; request_id?: string; errors?: Record<string, string> }
      | null;
    const why = problem?.detail || problem?.title || `The request failed with status ${response.status}.`;
    throw new ApiError(why, problem?.request_id ?? null, response.status, problem?.errors);
  }

  /** Reads an answer, and refuses one that is not of the shape the contract gives. */
  async function read<T>(path: string, fits: (answer: any) => boolean, method?: string, body?: string): Promise<T> {
    const response = await call(path, method, body);
    const answer = await response.json().catch(() => null);
    if (!answer || !fits(answer)) throw new ApiError(UNREADABLE, null, response.status);
    return answer as T;
  }
  const isSettings = (a: any) => !!(a.settings && a.active && a.limits);
  const send = async (path: string, method = "POST"): Promise<void> => void (await call(path, method));
  const onModel = (id: string, action: string) => `/engine/models/${encodeURIComponent(id)}/${action}`;

  async function infer<T>(route: string, field: string, model: string, picture: File) {
    const form = new FormData();
    form.set(field, picture, picture.name);
    form.set("model_id", model);
    const response = await call(route, "POST", form);
    return (await response.json()) as { data: T; meta: { latency_ms: number; request_id: string } };
  }

  return {
    status: () => read<Status>("/api/status", (a) => typeof a.port === "number" && typeof a.engine?.state === "string"),
    models: () => read<ModelList>("/api/models", (a) => Array.isArray(a.models)),
    requests: (after: number | null) =>
      read<{ requests: RequestEntry[]; next: number }>(`/api/requests?limit=200${after === null ? "" : `&after=${after}`}`, (a) => Array.isArray(a.requests)),
    activity: (model: string) =>
      read<Activity>(`/api/activity?minutes=60&model=${encodeURIComponent(model)}`, (a) => Array.isArray(a.points) && Array.isArray(a.models)),
    logs: (after: number | null, level: Level, model: string) =>
      read<{ lines: LogLine[]; next: number }>(
        `/api/logs?${new URLSearchParams({ ...(after === null ? {} : { after: String(after) }), level, model })}`,
        (a) => Array.isArray(a.lines),
      ),
    settings: () => read<SettingsAnswer>("/api/settings", isSettings),
    saveSettings: (settings: Settings) => read<SettingsAnswer>("/api/settings", isSettings, "PUT", JSON.stringify(settings)),
    restartEngine: () => send("/api/engine/restart"),
    // No body: the page does not know where a catalog file comes from.
    download: (id: string) => send(onModel(id, "download")),
    cancelDownload: (id: string) => send(onModel(id, "download"), "DELETE"),
    load: (id: string) => send(onModel(id, "load")),
    unload: (id: string) => send(onModel(id, "unload")),
    remove: (id: string) => send(`/engine/api/v1/models/${encodeURIComponent(id)}`, "DELETE"),
    importModel: async (form: FormData) => (await (await call("/api/models/import", "POST", form)).json()) as Model,
    async classify(model: string, picture: File) {
      const { data, meta } = await infer<{ predictions: Prediction[] }[]>("/engine/classify", "images", model, picture);
      return { predictions: data[0]?.predictions ?? [], latency_ms: meta.latency_ms, request_id: meta.request_id };
    },
    async detect(model: string, picture: File) {
      const { data, meta } = await infer<{ detections: Detection[] }>("/engine/detect", "image", model, picture);
      return { detections: data.detections, latency_ms: meta.latency_ms, request_id: meta.request_id };
    },
  };
}
