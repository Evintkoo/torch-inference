// Copyright (c) 2026 Torviello.
// TD-08: what the release log reads out of the GitHub releases API.
import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

import recorded from "../../tests/fixtures/github-releases.json";
import { serveFiles, withServeRelease } from "../../tests/fixtures/serve-release";

import { formatDate, parseReleases, releaseEntries, releaseUrl } from "./releases";

const base = { draft: false, prerelease: false, published_at: "2026-12-27T11:22:34Z" };
const PR = "* fix: a thing by @someone in https://github.com/Evintkoo/torch-inference/pull/7";

test("written notes give the title and the first paragraph, as plain text", () => {
  const body = "## Faster **images**\r\n\r\nRuns [ONNX](https://example.com) with `coreml`. Turn it on in the config file:\r\n\r\n```toml\nx = 1\n```\n\n## What's Changed\n" + PR;
  const [entry] = parseReleases([{ ...base, tag_name: "v1.3.0", body }]);
  expect(entry).toEqual({ version: "1.3.0", date: "2026-12-27", title: "Faster images", summary: "Runs ONNX with coreml.", highlights: [], changes: 1, serve: false });
});

test("generated notes give the engine changes a user meets, from the pull request titles", () => {
  const pr = (title: string) => `* ${title} by @someone in https://github.com/Evintkoo/torch-inference/pull/7`;
  const body = [
    "## What's Changed", pr("feat(landing): a new hero"), pr("feat(engine): built-in web UI at /ui (ticket 0082)"),
    pr("fix(serve): the image starts"), pr("test(engine): repeatable audio"), pr("perf(engine)!: faster by default"),
    pr("feat(engine): a fourth one"),
  ].join("\n");
  const [entry] = parseReleases([{ ...base, tag_name: "v1.2.0", body }]);
  expect(entry!.highlights).toEqual(["Built-in web UI at /ui", "The image starts", "Faster by default"]);
  expect(entry!.changes).toBe(6);
});

test("notes without an engine change give only the number of merged changes", () => {
  const body = `## What's Changed\n${PR}\n${PR}\n\n**Full Changelog**: https://github.com/x`;
  const [entry] = parseReleases([{ ...base, tag_name: "v1.2.0", body }]);
  expect(entry).toEqual({ version: "1.2.0", date: "2026-12-27", title: "", summary: "", highlights: [], changes: 2, serve: false });
});

test("drafts and pre-releases are left out, and the newest version comes first", () => {
  const entries = parseReleases([
    { ...base, tag_name: "v1.9.0", body: "" },
    { ...base, tag_name: "v1.10.0", body: null },
    { ...base, tag_name: "v2.0.0", body: "", draft: true, published_at: null },
    { ...base, tag_name: "v2.0.0-rc.1", body: "", prerelease: true },
  ]);
  expect(entries.map((e) => e.version)).toEqual(["1.10.0", "1.9.0"]);
});

test("an answer that is not a list of releases stops the build", () => {
  expect(() => parseReleases({ message: "Not Found" })).toThrow("not a list");
  expect(() => parseReleases([])).toThrow("no published release");
  expect(() => parseReleases([{ ...base, tag_name: 'v1.0.0"><script>', body: "" }])).toThrow("tag");
  expect(() => parseReleases([{ ...base, tag_name: "v1.0.0", body: "", published_at: "soon" }])).toThrow("date");
});

test("the Serve files are the three the Release workflow publishes", () => {
  const workflow = readFileSync(join(import.meta.dir, "../../../../.github/workflows/release.yml"), "utf8");
  const archives = [...workflow.matchAll(/\barchive: (torviello-serve-[^\s,}]+)/g)].map(([, name]) => name);
  expect(archives.sort()).toEqual([...serveFiles].sort());
});

test("no release recorded on 2026-12-31 holds the Serve files", () => {
  expect(parseReleases(recorded).map((e) => [e.version, e.serve])).toEqual([["1.3.0", false], ["1.2.0", false], ["1.1.0", false], ["1.0.0", false]]);
});

test("a release holds Serve only with the download of every system", () => {
  expect(parseReleases(withServeRelease())[0]).toMatchObject({ version: "1.4.0", serve: true });
  for (const missing of serveFiles) {
    expect(parseReleases(withServeRelease(serveFiles.filter((f) => f !== missing)))[0]!.serve).toBe(false);
  }
});

test("the committed copy is valid and links stay on the release pages", () => {
  expect(releaseEntries.length).toBeGreaterThan(0);
  expect(releaseUrl("1.3.0")).toBe("https://github.com/Evintkoo/torch-inference/releases/tag/v1.3.0");
  expect(formatDate("2026-12-07")).toBe("7 December 2026");
});
