// Copyright (c) 2026 Torviello.
// Every screen, fed with what the real server answered (recorded and kept
// current by ../../../tests/integration/answers.rs), and fed it again with every
// field that may be null set to null, as the shapes say which those are. A
// shape that lets a null through says nothing of the screen that then gets it.
import { open, until } from "./page";

import { afterEach, expect, test } from "bun:test";

import type { LogLine, RequestEntry } from "../../src/api";
import * as shapes from "../../src/shapes";
import { serve, type TestServer } from "../server";

type Answer = Record<string, unknown>;
const answers: Record<string, Answer[]> = await Bun.file(new URL("../../../tests/fixtures/answers.json", import.meta.url)).json();
const CALLS = ["status", "models", "requests", "activity", "logs", "settings"] as const;

/** `value` with null wherever `fits` allows it. With `within`, what may be null
    and has parts of its own is kept, and its parts are emptied instead. */
function emptied(value: unknown, fits: shapes.Fits, within: boolean): unknown {
  if (fits.orNull && !(within && fits.orNull.fields && value !== null)) return null;
  const inner = fits.orNull ?? fits;
  if (inner.items && Array.isArray(value)) return value.map((one) => emptied(one, inner.items!, within));
  if (inner.fields && typeof value === "object" && value !== null) {
    const given = value as Answer;
    return { ...given, ...Object.fromEntries(Object.entries(inner.fields).filter(([name]) => name in given).map(([name, one]) => [name, emptied(given[name], one, within)])) };
  }
  return value;
}

const VARIANTS = {
  "as recorded": (answer: Answer) => answer,
  "with every nullable field null": (answer: Answer, fits: shapes.Fits) => emptied(answer, fits, false),
  "with the parts of what may be null, null": (answer: Answer, fits: shapes.Fits) => emptied(answer, fits, true),
};

/** The nullable fields a shape names, and those of them a value has a place for. */
function nullable(fits: shapes.Fits, path: string): string[] {
  const inner = fits.orNull ?? fits;
  return [
    ...(fits.orNull ? [path] : []),
    ...(inner.items ? nullable(inner.items, `${path}[]`) : []),
    ...Object.entries(inner.fields ?? {}).flatMap(([name, one]) => nullable(one, `${path}.${name}`)),
  ];
}
function reached(value: unknown, fits: shapes.Fits, path: string): string[] {
  const inner = fits.orNull ?? fits;
  const own = fits.orNull ? [path] : [];
  if (inner.items && Array.isArray(value)) return [...own, ...value.flatMap((one) => reached(one, inner.items!, `${path}[]`))];
  if (!inner.fields || typeof value !== "object" || value === null) return own;
  const given = value as Answer;
  return [...own, ...Object.entries(inner.fields).filter(([name]) => name in given).flatMap(([name, one]) => reached(given[name], one, `${path}.${name}`))];
}

test("the recorded answers have a place for every field that may be null", () => {
  for (const call of CALLS) {
    const there = new Set(answers[call]!.flatMap((answer) => reached(answer, shapes[call], call)));
    expect(nullable(shapes[call], call).filter((path) => !there.has(path))).toEqual([]);
  }
});

/** What the page threw, or logged as an error, without any test noticing. */
const thrown: string[] = [];
const say = console.error;

let server: TestServer;
let page: ReturnType<typeof open> | undefined;
afterEach(() => {
  console.error = say;
  window.removeEventListener("error", heard);
  page?.close();
  page = undefined;
  server?.stop();
});

/** How many answers the call with most of them has. */
const ROUNDS = Math.max(...CALLS.map((call) => answers[call]!.length));

const heard = (event: unknown) => thrown.push(String((event as ErrorEvent).message));

for (const [variant, change] of Object.entries(VARIANTS)) {
  for (let round = 0; round < ROUNDS; round++) {
    test(`every screen holds what the server answered, ${variant} (${round + 1} of ${ROUNDS})`, async () => {
      const sent = Object.fromEntries(CALLS.map((call) => {
        const all = answers[call]!;
        return [call, change(all[Math.min(round, all.length - 1)]!, shapes[call]) as Answer];
      }));
      thrown.length = 0;
      console.error = (...parts: unknown[]) => void thrown.push(parts.join(" "));
      window.addEventListener("error", heard);
      // The lists the page asks for again with `after` go into the server's own
      // state, which honours it; the same whole answer twice is one no Serve gives.
      const { logs, requests, ...whole } = sent;
      server = serve({
        logs: logs!.lines as LogLine[],
        requests: requests!.requests as RequestEntry[],
        garbled: Object.fromEntries(Object.entries(whole).map(([call, answer]) => [`GET /api/${call}`, JSON.stringify(answer)])),
      });
      const shown = (page = open(server.url, "#/playground"));
      const ids = (sent.models!.models as { id: string }[]).map((m) => m.id);
      const lines = sent.logs!.lines as unknown[];
      for (const hash of ["#/playground", "#/models", ...ids.map((id) => `#/models/${id}`), "#/activity", "#/logs", "#/api", "#/settings"]) {
        shown.go(hash);
        await Bun.sleep(40);
        await until(() => !shown.text().includes("Fetching"), `${hash} to have its answers`);
        const label = hash.split("/")[1]!;
        const screen = shown.target.querySelector(`.tv-screen[aria-label="${label === "api" ? "API" : label[0]!.toUpperCase() + label.slice(1)}"]`);
        expect([hash, !!screen]).toEqual([hash, true]);
        expect([hash, /\b(null|undefined|NaN)\b/.exec(shown.text())?.[0]]).toEqual([hash, undefined]);
        expect([hash, shown.text().includes("cannot read")]).toEqual([hash, false]);
        if (hash === "#/logs") await until(() => screen!.querySelectorAll('[role="option"]').length === lines.length, `the ${lines.length} log lines`);
      }
      expect(thrown).toEqual([]);
    });
  }
}
