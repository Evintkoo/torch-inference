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

/** A refusal whose message is meant to be shown as text. */
export class ApiError extends Error {
  constructor(message: string, readonly requestId: string | null = null, readonly status: number | null = null) {
    super(message);
  }
}

export type Api = ReturnType<typeof createApi>;

export function createApi(base = "") {
  async function call(path: string, method = "GET", body?: FormData): Promise<Response> {
    const response = await fetch(base + path, { method, body }).catch(() => {
      throw new ApiError("Torviello Serve is not answering.");
    });
    if (response.ok) return response;
    const problem = (await response.json().catch(() => null)) as { detail?: string; title?: string; request_id?: string } | null;
    throw new ApiError(problem?.detail || problem?.title || `The request failed with status ${response.status}.`, problem?.request_id ?? null, response.status);
  }
  const read = async <T>(path: string): Promise<T> => (await call(path)).json() as Promise<T>;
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
    status: () => read<Status>("/api/status"),
    models: () => read<ModelList>("/api/models"),
    requests: (after: number | null) =>
      read<{ requests: RequestEntry[]; next: number }>(`/api/requests?limit=200${after === null ? "" : `&after=${after}`}`),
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
