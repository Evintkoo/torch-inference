// Copyright (c) 2026 Torviello.
// T-APP-7: the code shown is run as shown, by a real shell with the real curl,
// by Bun, and by Python where it has requests (otherwise its syntax is checked).
import { afterAll, expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

import { codeFor, type Language } from "../../src/calls";
import { serve } from "../server";

const server = serve();
const folder = mkdtempSync(join(tmpdir(), "calls-"));
afterAll(() => {
  server.stop();
  rmSync(folder, { recursive: true, force: true });
});

const python = Bun.which("python3");
const requests = !!python && Bun.spawnSync([python, "-c", "import requests"]).exitCode === 0;
const NAMES = [["classification", "cat.jpg"], ["detection", `a "b"; rm -f 'c' $(x) é, d\\e.png`]] as const;

const RUN: Record<Language, (code: string) => Promise<string[] | null>> = {
  curl: async (code) => ["sh", "-c", code],
  javascript: async (code) => {
    await Bun.write(join(folder, "call.mjs"), code);
    return [process.execPath, "call.mjs"];
  },
  python: async (code) => {
    if (!python) return null;
    await Bun.write(join(folder, "call.py"), code);
    return requests ? [python, "call.py"] : [python, "-c", "import ast; ast.parse(open('call.py').read())"];
  },
};

for (const language of ["curl", "python", "javascript"] as const) {
  // where requests is missing the Python call is not run: said here, and a failure in CI
  const unrun = language === "python" && !requests;
  test(unrun ? "the python call is only checked for syntax, not run: requests is missing" : `the ${language} call runs as shown, whatever the file is called`, async () => {
    if (unrun) expect(process.env.CI ?? "").toBe("");
    for (const [task, name] of NAMES) {
      await Bun.write(join(folder, name), "pixels");
      const code = codeFor(language, task, "my-model", name, server.url);
      expect(code).toContain("my-model");
      expect(code).toContain(server.url);
      const command = await RUN[language](code);
      if (!command) return;
      const before = server.requests.length;
      const run = Bun.spawn(command, { cwd: folder, stdout: "ignore", stderr: "pipe" });
      expect([await run.exited, await new Response(run.stderr).text().then((e) => (run.exitCode ? e : ""))]).toEqual([0, ""]);
      if (language === "python" && !requests) continue;
      expect(server.requests.length).toBe(before + 1);
      const sent = server.requests.at(-1)!;
      expect(sent.path).toBe(task === "classification" ? "/engine/classify" : "/engine/detect");
      expect(sent.form.model_id).toBe("my-model");
      const file = sent.form[task === "classification" ? "images" : "image"] as { name: string; bytes: Uint8Array };
      expect(new TextDecoder().decode(file.bytes)).toBe("pixels");
      // a quote in a name is written as %22, as a browser does
      // and some versions of Python's requests double a backslash
      expect(language === "python" ? file.name.replaceAll("\\\\", "\\") : file.name).toBe(name.replaceAll('"', "%22"));
    }
  });
}
