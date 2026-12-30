// Copyright (c) 2026 Torviello.
// Bun loader for Svelte single-file components, wired through bunfig [test]
// preload. Server-side rendering suites (the default) compile with
// generate: "server"; the DOM interaction category opts into the client
// runtime via SVELTE_COMPILE_MODE=client. The app itself builds through Vite.
import { readFileSync } from "node:fs";
import { join } from "node:path";

import { compile } from "svelte/compiler";

const generate = process.env.SVELTE_COMPILE_MODE === "client" ? "client" : "server";

const resolve = (name: string) => Bun.resolveSync(name, join(import.meta.dir, ".."));

// Bun picks the server build of "svelte", where onMount does nothing: a mounted
// app needs the client build.
const runtime = (name: string) =>
  name === "svelte" && generate === "client" ? join(resolve("svelte/package.json"), "..", "src", "index-client.js") : resolve(name);

Bun.plugin({
  name: "svelte",
  setup(build) {
    build.onLoad({ filter: /\.svelte$/ }, (args) => {
      // The suites assert markup and class contracts, so the component's
      // scoped <style> block is dropped before compiling: it would otherwise
      // stamp a generated hash class onto every element. Styles are verified
      // by the Vite build (unused-selector warnings) and the visual QA.
      const source = readFileSync(args.path, "utf8").replace(/<style[\s\S]*?<\/style>\s*$/, "");
      const { js, warnings } = compile(source, {
        filename: args.path,
        generate,
        runes: true,
      });
      for (const warning of warnings) {
        process.stderr.write(`[svelte] ${args.path}: ${warning.message}\n`);
      }
      // Design-unit components have no node_modules above them: point their
      // runtime imports at this unit's Svelte, as Vite's dedupe does.
      const contents = js.code.replace(/(from\s*|import\s*)(["'])(svelte(?:\/[^"']+)?)\2/g, (_, lead, quote, name) =>
        `${lead}${quote}${runtime(name)}${quote}`);
      return { contents, loader: "js" };
    });
  },
});
