// Copyright (c) 2026 Torviello.
import { afterAll, describe, expect, test } from "bun:test";

import { createApi } from "../../src/api";
import { detector, model, serve } from "../server";

const server = serve({ models: [model({ state: "loaded" }), detector()] });
const api = createApi(server.url);
afterAll(server.stop);

const photo = () => new File([new Uint8Array([1, 2, 3])], "cat.jpg", { type: "image/jpeg" });

describe("calls", () => {
  test("reads status and models", async () => {
    expect((await api.status()).engine.device).toBe("Neural Engine");
    expect((await api.models()).models.map((m) => m.id)).toEqual(["mobilenet", "dfine"]);
  });

  test("sends a photo with the field names the engine takes", async () => {
    const seen = await api.classify("mobilenet", photo());
    expect(seen.predictions[0]).toEqual({ label: "tabby cat", score: 0.82 });
    expect(seen.latency_ms).toBe(9);
    expect(server.sent("POST /engine/classify")[0]!.form).toEqual({
      model_id: "mobilenet", images: { name: "cat.jpg", bytes: new Uint8Array([1, 2, 3]) },
    });
    const found = await api.detect("dfine", photo());
    expect(found.detections[0]!.label).toBe("dog");
    expect(Object.keys(server.sent("POST /engine/detect")[0]!.form).sort()).toEqual(["image", "model_id"]);
  });

  test("acts on models at the listed routes, with ids escaped", async () => {
    await api.download("a b");
    await api.cancelDownload("dfine");
    await api.load("dfine");
    await api.unload("dfine");
    await api.remove("dfine");
    await api.restartEngine();
    expect(server.requests.slice(-6).map((r) => `${r.method} ${r.path}`)).toEqual([
      "POST /engine/models/a%20b/download", "DELETE /engine/models/dfine/download", "POST /engine/models/dfine/load",
      "POST /engine/models/dfine/unload", "DELETE /engine/api/v1/models/dfine", "POST /api/engine/restart",
    ]);
  });

  test("a problem answer is thrown with its detail", async () => {
    server.state.refuse["POST /engine/models/dfine/load"] = { status: 409, detail: "Unload another model first." };
    expect(api.load("dfine")).rejects.toThrow("Unload another model first.");
  });

  test("a server that is not there says so in plain words", async () => {
    const gone = serve();
    gone.stop();
    expect(createApi(gone.url).status()).rejects.toThrow("Torviello Serve is not answering.");
  });
});
