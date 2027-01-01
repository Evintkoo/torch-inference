// Copyright (c) 2026 Torviello.
// A real HTTP server that answers Serve's calls with the shapes written in
// ../../contracts/serve-api.md. Tests change `state` and read `requests`.
import { join } from "node:path";

import type { Activity, Detection, LogLine, Model, Prediction, RequestEntry, Settings, SettingsAnswer, Status } from "../src/api";

export const CSP = "default-src 'self'; img-src 'self' blob:";

export const model = (over: Partial<Model> = {}): Model => ({
  id: "mobilenet", name: "MobileNetV4 small", task: "classification", description: "Names what is in a photo.",
  source: "catalog", size_bytes: 15_086_122,
  licence: { name: "Apache-2.0", url: "https://www.apache.org/licenses/LICENSE-2.0", note: "Trained on ImageNet." },
  memory_bytes: 90 * 1024 ** 2, speed_ms: 4, measured_on: "Apple M4", recommended: true,
  state: "absent", downloaded_bytes: null, error: null, runs_on: null, ...over,
});

export const detector = (over: Partial<Model> = {}): Model =>
  model({ id: "dfine", name: "D-FINE small", task: "detection", size_bytes: 41_535_197, ...over });

/** Memory is counted in these; sizes of files are not. */
const MB = 1024 ** 2;
const GB = 1024 ** 3;

export const engine = (over: Partial<Status["engine"]> = {}): Status["engine"] => ({
  state: "running", version: "1.4.0", device: "coreml", memory_bytes: 1200 * MB,
  started_at: 1_798_600_000_000, reason: null, ...over,
});

export const settings = (over: Partial<Settings> = {}): Settings => ({
  model_dir: "/Users/someone/models", port: 8421, neural_engine: true, sessions: 0, threads: 0, max_upload_mb: 20, max_loaded_models: 3, ...over,
});

const LIMITS: SettingsAnswer["limits"] = {
  port: { min: 1024, max: 65535 }, sessions: { min: 0, max: 16 }, threads: { min: 0, max: 1024 },
  max_upload_mb: { min: 1, max: 512 }, max_loaded_models: { min: 0, max: 64 },
};

/** `count` minutes of readings ending at `now`; `rps` gives the requests of each. */
export const points = (rps: (number | null)[], now = 1_798_600_000_000): Activity["points"] =>
  rps.map((value, i) => ({
    at: now - (rps.length - 1 - i) * 60_000, rps: value, p50_ms: value ? 12 : null, p99_ms: value ? 48 : null,
    errors: 0, memory_bytes: 1200 * MB, queue: 0,
  }));

export const line = (seq: number, over: Partial<LogLine> = {}): LogLine => ({
  seq, at: 1_798_600_000_000 + seq * 1000, level: "info", event: "model_loaded", model: "mobilenet", text: `line ${seq}`, ...over,
});

const RANK = { error: 0, warn: 1, info: 2, debug: 3 };

export interface Sent {
  method: string;
  path: string;
  query: string;
  /** Multipart fields; a file is kept as its name and bytes. */
  form: Record<string, string | { name: string; bytes: Uint8Array }>;
  body: string;
}

export interface State {
  engine: Status["engine"];
  models: Model[];
  predictions: Prediction[];
  detections: Detection[];
  /** What Serve has answered, from any program; the engine routes add to it. */
  requests: RequestEntry[];
  computerMemory: number | null;
  availableMemory: number | null;
  /** When this Serve started; a test moves it to stand for a restart. */
  startedAt: number;
  points: Activity["points"];
  perModel: Activity["models"];
  logs: LogLine[];
  settings: Settings;
  /** Started with `--port`; left out, the answer lacks `port_given`, as an older Serve's does. */
  portGiven?: boolean;
  /** The saved port another program had at the start. */
  portTaken?: number;
  /** The settings in use; a restart takes the saved ones. */
  active: Settings;
  /** Answer every "METHOD /path" with this text, as it is, until it is taken away. */
  garbled: Record<string, string>;
  /** A "METHOD /path" whose connection is cut without an answer. */
  drop?: string;
  /** Milliseconds to wait before answering "METHOD /path". */
  slow: Record<string, number>;
  /** Answer the next call to this "METHOD /path" with a problem. */
  /** Refuses one "METHOD /path" once; `body` replaces the problem that is sent. */
  refuse: Record<string, { status: number; detail: string; body?: string }>;
}

const problem = (status: number, detail: string) =>
  new Response(JSON.stringify({ title: "Refused", status, code: "test.refused", detail }),
    { status, headers: { "content-type": "application/problem+json" } });

const envelope = (data: unknown, id: string, request: string) =>
  Response.json({ data, meta: { latency_ms: 9, model_id: id, postprocessing_applied: true, version: "1", request_id: request } });

/** `port` brings a stopped server back at its old address. */
export function serve(start: Partial<State> = {}, files?: string, port = 0) {
  const state: State = {
    engine: engine(), models: [model()], refuse: {}, requests: [], computerMemory: 16 * GB, availableMemory: 8 * GB,
    startedAt: 1_798_500_000_000, slow: {}, garbled: {},
    points: [], perModel: [], logs: [], settings: settings(), active: settings(),
    predictions: [{ label: "tabby cat", score: 0.82 }, { label: "tiger cat", score: 0.114 }],
    detections: [{ class_id: 16, label: "dog", confidence: 0.91, box: { x: 2, y: 4, width: 8, height: 6 } }],
    ...start,
  };
  const requests: Sent[] = [];
  const set = (id: string, over: Partial<Model>) => {
    state.models = state.models.map((m) => (m.id === id ? { ...m, ...over } : m));
  };

  /** Adds one answered request, as Serve would, and gives its id. */
  const note = (id: string, task: Model["task"], over: Partial<RequestEntry> = {}): string => {
    const seq = (state.requests.at(-1)?.seq ?? 0) + 1;
    const request_id = `req-${seq}`;
    state.requests.push({ seq, at: 1_798_600_000_000 + seq, request_id, model: id, task, ms: 9, error: null, ...over });
    return request_id;
  };

  async function record(request: Request, path: string): Promise<Sent> {
    const sent: Sent = { method: request.method, path, query: new URL(request.url).search, form: {}, body: "" };
    if (request.headers.get("content-type")?.startsWith("multipart/")) {
      for (const [key, value] of await request.formData()) {
        // a form ends its lines with CR LF, in browsers and in newer Buns; Serve reads both
        sent.form[key] = typeof value === "string" ? value.replaceAll("\r\n", "\n") : { name: value.name, bytes: await value.bytes() };
      }
    } else sent.body = await request.text();
    return sent;
  }

  function answer(method: string, path: string, sent: Sent, query: URLSearchParams): Response {
    const call = `${method} ${path}`;
    const refusal = state.refuse[call];
    if (refusal) {
      delete state.refuse[call];
      if (refusal.body !== undefined) return new Response(refusal.body, { status: refusal.status });
      return problem(refusal.status, refusal.detail);
    }
    const garbled = state.garbled[call];
    if (garbled !== undefined) {
      return new Response(garbled, { headers: { "content-type": "application/json" } });
    }
    if (call === "GET /api/activity") {
      // as Serve answers: `model` narrows the points, never the list of models
      return Response.json({ now: 1_798_600_000_000, points: state.points, models: state.perModel });
    }
    if (call === "GET /api/logs") {
      const after = Number(query.get("after") ?? 0);
      const [level, model] = [query.get("level") as LogLine["level"] | null, query.get("model")];
      const lines = state.logs.filter((l) => l.seq > after && (!level || RANK[l.level] <= RANK[level]) && (!model || l.model === model));
      return Response.json({ lines, next: state.logs.at(-1)?.seq ?? 0 });
    }
    if (call === "GET /api/settings" || call === "PUT /api/settings") {
      const answered = () => ({ settings: state.settings, active: state.active, limits: LIMITS, port_given: state.portGiven, port_taken: state.portTaken ?? null });
      if (method === "GET") return Response.json(answered());
      const next = JSON.parse(sent.body) as Settings;
      const errors = Object.fromEntries(Object.entries(LIMITS).flatMap(([name, { min, max }]) => {
        const value = next[name as keyof Settings];
        return typeof value === "number" && Number.isInteger(value) && value >= min && value <= max ? [] : [[name, `Use ${min} to ${max}.`]];
      }));
      if (Object.keys(errors).length) {
        return new Response(JSON.stringify({ title: "Refused", status: 422, code: "settings.invalid", detail: "Some settings cannot be used.", errors }),
          { status: 422, headers: { "content-type": "application/problem+json" } });
      }
      state.settings = next;
      return Response.json(answered());
    }
    if (call === "GET /api/status") return Response.json({ serve_version: "1.4.0", port: server.port, serve_started_at: state.startedAt, engine: state.engine });
    if (call === "GET /api/models") return Response.json({
      models: state.models, disk_free_bytes: 20_000_000_000, computer_memory_bytes: state.computerMemory, available_memory_bytes: state.availableMemory,
    });
    if (call === "GET /api/requests") {
      const after = Number(query.get("after") ?? 0);
      const newer = state.requests.filter((r) => r.seq > after).slice(-Number(query.get("limit") ?? 200));
      return Response.json({ requests: newer, next: state.requests.at(-1)?.seq ?? 0 });
    }
    if (call === "POST /api/engine/restart") {
      state.engine = engine({ state: "starting" });
      // the port is Serve's own, in use until Serve ends
      state.active = { ...state.settings, port: state.active.port };
      return new Response(null, { status: 202 });
    }
    if (call === "POST /api/models/import") {
      const added = model({ id: "mine", name: String(sent.form.name), task: sent.form.task as Model["task"], source: "user", licence: null, recommended: false, state: "ready" });
      state.models = [...state.models, added];
      return Response.json(added, { status: 201 });
    }
    if (call === "POST /engine/classify") {
      const id = String(sent.form.model_id);
      return envelope([{ index: 0, predictions: state.predictions }], id, note(id, "classification"));
    }
    if (call === "POST /engine/detect") {
      const id = String(sent.form.model_id);
      return envelope({ detection_count: state.detections.length, detections: state.detections }, id, note(id, "detection"));
    }
    const route = /^\/engine\/(?:api\/v1\/)?models\/([^/]+)(?:\/(download|load|unload))?$/.exec(path);
    if (route) {
      const id = decodeURIComponent(route[1]!);
      const change: Record<string, Partial<Model>> = {
        "POST download": { state: "downloading", downloaded_bytes: 0, error: null },
        "DELETE download": { state: "absent", downloaded_bytes: null },
        "POST load": { state: "loading" },
        "POST unload": { state: "ready" },
        "DELETE undefined": { state: "absent", downloaded_bytes: null },
      };
      const over = change[`${method} ${route[2]}`];
      if (over) {
        set(id, over);
        return new Response(null, { status: route[2] ? 202 : 204 });
      }
    }
    return problem(404, "No such route.");
  }

  const server = Bun.serve({
    port,
    hostname: "127.0.0.1",
    // a delayed answer must not have its connection dropped, or Chrome may send the call again
    idleTimeout: 255,
    async fetch(request, server) {
      const { pathname: path, searchParams } = new URL(request.url);
      if (path.startsWith("/api/") || path.startsWith("/engine/")) {
        const sent = await record(request, path);
        requests.push(sent);
        if (state.drop === `${request.method} ${path}`) {
          server.timeout(request, 1);
          await Bun.sleep(30_000);
        }
        const wait = state.slow[`${request.method} ${path}`];
        if (wait) await Bun.sleep(wait);
        return answer(request.method, path, sent, searchParams);
      }
      // the page's own label files, as the built page would send them
      const gone = path.startsWith("/labels/") ? state.refuse[`GET ${path}`] : undefined;
      if (gone) {
        delete state.refuse[`GET ${path}`];
        return problem(gone.status, gone.detail);
      }
      if (path.startsWith("/labels/")) return new Response(Bun.file(join(import.meta.dir, "../../catalog", path)));
      const file = files ? Bun.file(join(files, path === "/" ? "index.html" : path)) : null;
      if (!file || !(await file.exists())) return new Response("Not found", { status: 404 });
      return new Response(file, { headers: { "content-security-policy": CSP } });
    },
  });

  return {
    url: `http://127.0.0.1:${server.port}`,
    state,
    requests,
    set,
    note,
    sent: (call: string) => requests.filter((r) => `${r.method} ${r.path}` === call),
    stop: () => server.stop(true),
  };
}

export type TestServer = ReturnType<typeof serve>;
