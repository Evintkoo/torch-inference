// Copyright (c) 2026 Torviello.
// Shared helpers, token handling, navigation, status and model screens.
// Server strings reach the page through textContent only.
"use strict";

const TOKEN_KEY = "torviello.bearer";
const $ = (id) => document.getElementById(id);

function savedToken() {
  try {
    return sessionStorage.getItem(TOKEN_KEY) || "";
  } catch {
    return "";
  }
}

let bearer = savedToken();

function keepToken(value) {
  bearer = value;
  try {
    if (value) sessionStorage.setItem(TOKEN_KEY, value);
    else sessionStorage.removeItem(TOKEN_KEY);
  } catch {
    // Storage is blocked: the token stays in memory for this page only.
  }
  $("token-state").textContent = value ? "Token set for this tab" : "No token";
}

// The engine's 413 does not say which limit was hit, so name the ones an
// upload can hit. It cannot tell this page its configured values either.
function tooLarge(form) {
  let bytes = 0;
  for (const value of form.values()) if (value instanceof Blob) bytes += value.size;
  return `payload_too_large: the engine refused this upload (${(bytes / 1048576).toFixed(1)} MiB) as too large. ` +
    "Its request size limit is INFERENCE_MAX_BODY_BYTES (1 MiB by default): raise it and restart the engine. " +
    "Too many images (INFERENCE_MAX_BATCH_SIZE) or audio over 120 seconds are refused the same way.";
}

// Every call to the engine goes through here, on this origin only.
async function api(method, path, options = {}) {
  const headers = {};
  if (bearer) headers.Authorization = `Bearer ${bearer}`;
  let body = options.body;
  if (options.json !== undefined) {
    headers["Content-Type"] = "application/json";
    body = JSON.stringify(options.json);
  }
  const url = path.replace("{id}", encodeURIComponent(options.id || ""));
  const response = await fetch(url, { method, headers, body, cache: "no-store", credentials: "omit" });
  if (!response.ok && !(options.accept || []).includes(response.status)) {
    let problem = {};
    try {
      problem = await response.json();
    } catch {
      // Not a problem document; the status alone is reported.
    }
    const upload = response.status === 413 && body instanceof FormData;
    const error = new Error(upload ? tooLarge(body) : `${problem.code || response.status}: ${problem.detail || response.statusText}`);
    error.status = response.status;
    throw error;
  }
  return options.blob ? response.blob() : response.json();
}

function element(tag, text, className) {
  const node = document.createElement(tag);
  if (text !== undefined) node.textContent = String(text);
  if (className) node.className = className;
  return node;
}

function fields(list, entries) {
  list.replaceChildren();
  for (const [name, value] of entries) {
    const shown = Array.isArray(value) ? value.join(", ") || "none" : (value ?? "unknown");
    list.append(element("dt", name), element("dd", shown));
  }
}

// Run one action, showing its failure in the screen's alert line.
async function guarded(errorId, work, button) {
  const alert = $(errorId);
  alert.hidden = true;
  if (button) button.disabled = true;
  try {
    await work();
  } catch (error) {
    alert.textContent = error.message;
    alert.hidden = false;
  } finally {
    if (button) button.disabled = false;
  }
}

function onSubmit(formId, errorId, work) {
  const form = $(formId);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    guarded(errorId, work, form.querySelector('button[type="submit"]'));
  });
}

function loadStatus() {
  return guarded("status-error", async () => {
    const health = await api("GET", "/health");
    fields($("health"), [
      ["status", health.status],
      ["version", health.version],
      ["uptime", `${Math.round(health.uptime_ms / 1000)} s`],
    ]);
    const ready = await api("GET", "/health/ready", { accept: [503] });
    fields($("readiness"), [
      ["ready", ready.ready ? "yes" : "no"],
      ["waiting for", ready.pending],
      ["failed", ready.failed],
      ["loaded models", ready.loaded_models],
      ["backend", ready.backend],
    ]);
    fields($("device"), Object.entries(ready.accelerator || {}).map(([name, value]) => [name.replaceAll("_", " "), value]));
  });
}

let models = [];
let selectedModel = "";

async function fetchModels() {
  models = (await api("GET", "/models")).data;
  for (const select of document.querySelectorAll("select[data-task]")) {
    const previous = select.value;
    const loaded = (id) => models.some((model) => model.model_id === id && model.load_state === "ready");
    const usable = models.filter((model) => model.task === select.dataset.task);
    usable.sort((a, b) => Number(b.load_state === "ready") - Number(a.load_state === "ready"));
    select.replaceChildren(...usable.map((model) => {
      const option = element("option", `${model.display_name} (${model.load_state === "ready" ? "loaded" : "not loaded"})`);
      option.value = model.model_id;
      return option;
    }));
    // Keep the operator's choice, but never one that cannot run while another can.
    const keep = usable.some((model) => model.model_id === previous);
    if (keep && (loaded(previous) || !loaded(usable[0].model_id))) select.value = previous;
  }
}

function actionButton(label, enabled, work) {
  const button = element("button", label, "quiet");
  button.type = "button";
  button.disabled = !enabled;
  button.addEventListener("click", () => guarded("models-error", work, button));
  return button;
}

function renderModels() {
  $("models-body").replaceChildren(...models.map((model) => {
    const loaded = model.load_state === "ready";
    const row = document.createElement("tr");
    const name = element("td");
    name.append(element("div", model.display_name), element("code", model.model_id));
    const files = element("td");
    files.append(element("span", model.download_state, `badge ${model.download_state}`));
    const runtime = element("td");
    runtime.append(element("span", loaded ? "loaded" : model.load_state, `badge ${loaded ? "loaded" : ""}`));
    const actions = element("div", undefined, "actions");
    actions.append(
      actionButton("Load", model.locally_available && !loaded, async () => {
        await api("POST", "/models/{id}/load", { id: model.model_id });
        await refreshModels();
      }),
      actionButton("Unload", loaded, async () => {
        await api("POST", "/models/{id}/unload", { id: model.model_id });
        await refreshModels();
      }),
      actionButton("Details", true, () => showModel(model.model_id)),
    );
    const last = element("td");
    last.append(actions);
    const task = element("td", model.task);
    // Shown as the cell's caption when the table stacks on a narrow screen.
    task.dataset.label = "Task";
    files.dataset.label = "Files";
    runtime.dataset.label = "Runtime";
    row.append(name, task, files, runtime, last);
    return row;
  }));
}

async function refreshModels() {
  await fetchModels();
  renderModels();
}

async function showModel(id) {
  const detail = (await api("GET", "/models/{id}", { id })).data;
  selectedModel = id;
  $("model-detail").hidden = false;
  $("model-detail-title").textContent = detail.display_name;
  fields($("model-detail-fields"), [
    ["id", detail.model_id],
    ["description", detail.description],
    ["version", detail.version],
    ["format", detail.format],
    ["size", `${detail.size_bytes} bytes`],
    ["digest", detail.asset_digest],
    ["license", detail.provenance.license],
  ]);
  $("download-progress").textContent = "";
}

function downloadSource() {
  const scheme = $("download-scheme").value;
  if (scheme === "https") return { scheme, url: $("download-url").value.trim() };
  if (scheme === "local") return { scheme, path: $("download-path").value.trim() };
  return {
    scheme,
    repository: $("download-repository").value.trim(),
    revision: $("download-revision").value.trim(),
    file: $("download-file").value.trim(),
  };
}

// The progress stream cannot carry the token from EventSource, so poll status.
async function followDownload(id) {
  for (;;) {
    const job = (await api("GET", "/models/{id}/status", { id })).data;
    const note = job.safe_message ? ` (${job.error_code}: ${job.safe_message})` : "";
    $("download-progress").textContent = `${id}: ${job.state}, ${Math.round(job.percent)}%${note}`;
    if (["ready", "failed", "cancelled"].includes(job.state)) return;
    await new Promise((resolve) => setTimeout(resolve, 2000));
  }
}

function showScreen(name) {
  for (const button of document.querySelectorAll("nav button")) {
    const current = button.dataset.screen === name;
    if (current) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
    $(`screen-${button.dataset.screen}`).hidden = !current;
  }
  if (name === "status") loadStatus();
  else if (name === "models") guarded("models-error", refreshModels);
  else guarded(`${name}-error`, fetchModels);
}

keepToken(bearer);
for (const button of document.querySelectorAll("nav button")) {
  button.addEventListener("click", () => showScreen(button.dataset.screen));
}
$("token-form").addEventListener("submit", (event) => {
  event.preventDefault();
  keepToken($("token").value.trim());
  $("token").value = "";
  showScreen(document.querySelector('nav button[aria-current="page"]').dataset.screen);
});
// Reload so no result fetched with the old token stays on screen.
$("token-forget").addEventListener("click", () => {
  keepToken("");
  location.reload();
});
$("status-refresh").addEventListener("click", loadStatus);
$("models-refresh").addEventListener("click", () => guarded("models-error", refreshModels));
$("download-scheme").addEventListener("change", () => {
  for (const label of document.querySelectorAll("[data-scheme]")) {
    label.hidden = label.dataset.scheme !== $("download-scheme").value;
  }
});
onSubmit("download-form", "models-error", async () => {
  const id = selectedModel;
  await api("POST", "/models/{id}/download", { id, json: { source: downloadSource() } });
  await followDownload(id);
  await refreshModels();
});
loadStatus();
