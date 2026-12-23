// Copyright (c) 2026 Torviello.
// Classify, detect, speak and transcribe screens. Uses the helpers in app.js.
"use strict";

const percent = (value) => `${(value * 100).toFixed(1)}%`;

function meta(id, response) {
  const info = response.meta;
  $(id).textContent = `${info.model_id} on ${info.backend}, ${info.latency_ms} ms, request ${info.request_id}`;
}

onSubmit("classify-form", "classify-error", async () => {
  const files = [...$("classify-files").files];
  const form = new FormData();
  form.append("model_id", $("classify-model").value);
  form.append("top_k", $("classify-top").value);
  for (const file of files) form.append("images", file);
  $("classify-results").replaceChildren();
  $("classify-meta").textContent = "Running";
  try {
    const response = await api("POST", "/classify", { body: form });
    meta("classify-meta", response);
    $("classify-results").replaceChildren(...response.data.map((result) => {
      const card = element("article");
      card.append(element("h2", files[result.index]?.name ?? `image ${result.index + 1}`));
      for (const prediction of result.predictions) {
        const bar = element("progress");
        bar.max = 1;
        bar.value = prediction.score;
        const row = element("div", undefined, "score");
        row.append(element("span", prediction.label), bar, element("span", percent(prediction.score)));
        card.append(row);
      }
      return card;
    }));
  } catch (error) {
    $("classify-meta").textContent = "";
    throw error;
  }
});

// Boxes are in source-image pixels. Small images are scaled up so they can be read.
function drawDetections(bitmap, detections) {
  const canvas = $("detect-canvas");
  const longest = Math.max(bitmap.width, bitmap.height);
  const scale = Math.min(Math.max(longest, 480), 1280) / longest;
  canvas.width = Math.round(bitmap.width * scale);
  canvas.height = Math.round(bitmap.height * scale);
  const context = canvas.getContext("2d");
  context.imageSmoothingEnabled = scale <= 1;
  context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  const style = getComputedStyle(document.documentElement);
  const color = style.getPropertyValue("--action-primary").trim();
  const ink = style.getPropertyValue("--action-label").trim();
  context.lineWidth = 3;
  context.font = "600 14px sans-serif";
  context.textBaseline = "top";
  for (const { label, confidence, box } of detections) {
    const x = box.x * scale;
    const y = box.y * scale;
    context.strokeStyle = color;
    context.strokeRect(x, y, box.width * scale, box.height * scale);
    const text = `${label} ${percent(confidence)}`;
    const top = Math.max(y - 20, 0);
    context.fillStyle = color;
    context.fillRect(x, top, context.measureText(text).width + 8, 20);
    context.fillStyle = ink;
    context.fillText(text, x + 4, top + 3);
  }
  canvas.hidden = false;
}

// The engine reads pixels as stored and ignores EXIF rotation, but browsers
// apply it. Drop the Exif segment so the boxes land on what the engine saw.
async function asStored(file) {
  const bytes = new Uint8Array(await file.arrayBuffer());
  if (bytes[0] !== 0xff || bytes[1] !== 0xd8) return file;
  const parts = [bytes.subarray(0, 2)];
  let at = 2;
  // Metadata segments run from the start of the file to the scan (0xDA).
  while (at + 4 <= bytes.length && bytes[at] === 0xff && bytes[at + 1] !== 0xda) {
    const end = at + 2 + (bytes[at + 2] << 8 | bytes[at + 3]);
    const exif = bytes[at + 1] === 0xe1 && String.fromCharCode(...bytes.subarray(at + 4, at + 8)) === "Exif";
    if (!exif) parts.push(bytes.subarray(at, end));
    at = end;
  }
  parts.push(bytes.subarray(at));
  return new Blob(parts, { type: file.type });
}

onSubmit("detect-form", "detect-error", async () => {
  const file = $("detect-file").files[0];
  const form = new FormData();
  form.append("model_id", $("detect-model").value);
  form.append("image", file);
  form.append("confidence_threshold", $("detect-confidence").value);
  form.append("iou_threshold", $("detect-iou").value);
  $("detect-canvas").hidden = true;
  $("detect-table").hidden = true;
  $("detect-meta").textContent = "Running";
  try {
    const response = await api("POST", "/detect", { body: form });
    const bitmap = await createImageBitmap(await asStored(file));
    drawDetections(bitmap, response.data.detections);
    bitmap.close();
    meta("detect-meta", response);
    $("detect-meta").textContent = `${response.data.detection_count} found. ${$("detect-meta").textContent}`;
    $("detect-body").replaceChildren(...response.data.detections.map(({ label, confidence, box }) => {
      const row = element("tr");
      row.append(element("td", label), element("td", percent(confidence), "mono"));
      for (const value of [box.x, box.y, box.width, box.height]) row.append(element("td", value.toFixed(1), "mono"));
      return row;
    }));
    $("detect-table").hidden = false;
  } catch (error) {
    $("detect-meta").textContent = "";
    throw error;
  }
});

let speechUrl = "";

onSubmit("speak-form", "speak-error", async () => {
  const audio = $("speak-audio");
  audio.hidden = true;
  $("speak-meta").textContent = "Synthesizing";
  try {
    const wav = await api("POST", "/tts", {
      json: { text: $("speak-text").value, model_id: $("speak-model").value, format: "wav" },
      blob: true,
    });
    if (speechUrl) URL.revokeObjectURL(speechUrl);
    speechUrl = URL.createObjectURL(wav);
    audio.src = speechUrl;
    audio.hidden = false;
    $("speak-meta").textContent = `${wav.size} bytes of WAV audio`;
    // Autoplay may be refused; the controls still play it.
    audio.play().catch(() => {});
  } catch (error) {
    $("speak-meta").textContent = "";
    throw error;
  }
});

onSubmit("transcribe-form", "transcribe-error", async () => {
  const form = new FormData();
  form.append("model_id", $("transcribe-model").value);
  form.append("file", $("transcribe-file").files[0]);
  $("transcribe-text").hidden = true;
  $("transcribe-meta").textContent = "Transcribing";
  try {
    const response = await api("POST", "/stt", { body: form });
    $("transcribe-text").textContent = response.data.text || "(no speech recognized)";
    $("transcribe-text").hidden = false;
    meta("transcribe-meta", response);
    $("transcribe-meta").textContent += `, language ${response.data.language}, ${response.data.duration_ms} ms of audio`;
  } catch (error) {
    $("transcribe-meta").textContent = "";
    throw error;
  }
});
