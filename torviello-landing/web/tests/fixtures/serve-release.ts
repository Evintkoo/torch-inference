// Copyright (c) 2026 Torviello.
// github-releases.json is the answer of the GitHub releases API as recorded on
// 2026-12-31 (the fields the site reads). No release holds Serve yet, so the
// release with it is derived: the newest recorded one, with the next version and
// the archive names of .github/workflows/release.yml added to its files.
import recorded from "./github-releases.json";

export const serveFiles = ["torviello-serve-linux-x86_64.tar.gz", "torviello-serve-macos-arm64.tar.gz", "torviello-serve-windows-x86_64.zip"];

export function withServeRelease(files: readonly string[] = serveFiles) {
  const newest = recorded[0]!;
  const release = { ...newest, tag_name: "v1.4.0", assets: [...newest.assets, ...files.map((name) => ({ name }))] };
  return [release, ...recorded];
}
