// Copyright (c) 2026 Torviello.
// What an answer of each call has to hold, as ../../contracts/serve-api.md and
// the engine's contract write it. Anything else is an answer that cannot be read.

/** A check, and what it is made of, so that a test can make from the shapes
    themselves every answer they allow to be empty. */
export type Fits = ((value: unknown) => boolean) & {
  /** What the value is when it is not null. */
  orNull?: Fits;
  items?: Fits;
  fields?: Record<string, Fits>;
};

const num: Fits = (v) => typeof v === "number" && Number.isFinite(v);
const str: Fits = (v) => typeof v === "string";
const bool: Fits = (v) => typeof v === "boolean";
const orNull = (fits: Fits): Fits => Object.assign((v: unknown) => v === null || fits(v), { orNull: fits });
/** A field an older Serve does not send. */
const optional = (fits: Fits): Fits => Object.assign((v: unknown) => v === undefined || fits(v), { orNull: fits.orNull, items: fits.items, fields: fits.fields });
const oneOf = (...words: string[]): Fits => (v) => words.includes(v as string);
const list = (fits: Fits): Fits => Object.assign((v: unknown) => Array.isArray(v) && v.every(fits), { items: fits });
const shape = (fields: Record<string, Fits>): Fits => Object.assign(
  (v: unknown) => typeof v === "object" && v !== null && Object.entries(fields).every(([name, fits]) => fits((v as Record<string, unknown>)[name])),
  { fields },
);

export const status = shape({
  serve_version: str,
  port: num,
  serve_started_at: num,
  engine: shape({
    state: oneOf("starting", "running", "restarting", "stopped"),
    device: orNull(str),
    memory_bytes: orNull(num),
    reason: orNull(str),
  }),
});

export const model = shape({
  id: str,
  name: str,
  task: oneOf("classification", "detection"),
  description: str,
  source: oneOf("catalog", "user"),
  size_bytes: orNull(num),
  licence: orNull(shape({ name: str, url: str, note: orNull(str) })),
  memory_bytes: orNull(num),
  speed_ms: orNull(num),
  measured_on: orNull(str),
  recommended: bool,
  state: oneOf("absent", "downloading", "ready", "loading", "loaded", "failed"),
  downloaded_bytes: orNull(num),
  error: orNull(str),
  failure: optional(orNull(oneOf("download", "load", "file"))),
  runs_on: optional(orNull(str)),
});

export const models = shape({
  models: list(model), disk_free_bytes: orNull(num), computer_memory_bytes: orNull(num), available_memory_bytes: orNull(num),
});

export const requests = shape({
  next: num,
  requests: list(shape({ seq: num, at: num, request_id: orNull(str), model: orNull(str), task: str, ms: orNull(num), error: orNull(str) })),
});

export const activity = shape({
  now: num,
  points: list(shape({ at: num, rps: orNull(num), p50_ms: orNull(num), p99_ms: orNull(num), errors: orNull(num), memory_bytes: orNull(num), queue: orNull(num) })),
  models: list(shape({ id: str, requests: num, errors: num, p50_ms: orNull(num), p99_ms: orNull(num) })),
});

export const logs = shape({
  next: num,
  lines: list(shape({ seq: num, at: num, level: oneOf("error", "warn", "info", "debug"), event: orNull(str), model: orNull(str), text: str })),
});

const values = shape({
  model_dir: str, port: num, neural_engine: orNull(bool), sessions: num, threads: num, max_upload_mb: num, max_loaded_models: num,
});
export const settings = shape({
  settings: values,
  active: values,
  port_given: optional(bool),
  port_taken: optional(orNull(num)),
  limits: (v) => typeof v === "object" && v !== null && Object.values(v).every(shape({ min: num, max: num })),
});

const meta = shape({ latency_ms: num, request_id: str });
export const classified = shape({ meta, data: list(shape({ predictions: list(shape({ label: str, score: num })) })) });
export const detected = shape({
  meta,
  data: shape({ detections: list(shape({ label: str, confidence: num, box: shape({ x: num, y: num, width: num, height: num }) })) }),
});

/** The engine's bare words, as Serve says them of a model that was refused
    (src/domain/listing.rs): beside a button they explain nothing. */
const SAID: Record<string, string> = {
  "model capacity exceeded": "The model was not loaded: as many models as the limit allows are loaded already. Unload one, then load it.",
  "model backend unavailable": "The engine could not run this model.",
  "model digest mismatch": "The model was not loaded: its file has changed since it was saved.",
};

/** What a refusal says, taking only the parts that are of the contract's shape. */
export function refusal(body: unknown): { why: string; requestId: string | null; fields: Record<string, string> } {
  const problem = (typeof body === "object" && body !== null ? body : {}) as Record<string, unknown>;
  const text = (v: unknown) => (typeof v === "string" ? v : "");
  const errors = problem.errors;
  const named = typeof errors === "object" && errors !== null && !Array.isArray(errors) ? Object.entries(errors) : [];
  return {
    why: SAID[text(problem.detail)] ?? (text(problem.detail) || text(problem.title)),
    requestId: text(problem.request_id) || null,
    fields: Object.fromEntries(named.filter(([, why]) => str(why))) as Record<string, string>,
  };
}
