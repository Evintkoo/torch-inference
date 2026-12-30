// Copyright (c) 2026 Torviello.
// The copied command is run as shown, by a real shell and the real curl.
import { afterAll, expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { curlFor } from "../../src/curl";
import { serve } from "../server";

const server = serve();
const folder = mkdtempSync(join(tmpdir(), "curl-"));
afterAll(() => {
  server.stop();
  rmSync(folder, { recursive: true, force: true });
});

test("runs as shown, whatever the file is called", async () => {
  for (const [task, name] of [["classification", "cat.jpg"], ["detection", `a "b"; rm -f 'c' $(x) é, d\\e.png`]] as const) {
    await Bun.write(join(folder, name), "pixels");
    const command = curlFor(task, "my-model", name, server.url);
    const run = Bun.spawn(["sh", "-c", command], { cwd: folder, stdout: "ignore", stderr: "pipe" });
    expect(await run.exited).toBe(0);
    const field = task === "classification" ? "images" : "image";
    const sent = server.requests.at(-1)!;
    expect(sent.path).toBe(task === "classification" ? "/engine/classify" : "/engine/detect");
    expect(sent.form.model_id).toBe("my-model");
    const file = sent.form[field] as { name: string; bytes: Uint8Array };
    expect(new TextDecoder().decode(file.bytes)).toBe("pixels");
    // curl writes a quote in a name as %22, as a browser does
    expect(file.name).toBe(name.replaceAll('"', "%22"));
  }
});
