// Copyright (c) 2026 Torviello.
// TD-08: the published releases, read from the GitHub releases API by
// scripts/sync-releases.ts. The deploy workflow refreshes releases.json before
// each build; the committed copy serves local builds and tests.
import data from "./releases.json";
import { links } from "./site";

export interface ReleaseEntry {
  version: string;
  /** Publication day, UTC, as YYYY-MM-DD. */
  date: string;
  /** Empty when the notes hold only GitHub's generated list. */
  title: string;
  summary: string;
  /** Without a title: up to three engine changes, from the pull request titles. */
  highlights: string[];
  /** Pull requests in GitHub's generated list. */
  changes: number;
  /** Holds the download of Torviello Serve for every system (TD-10). */
  serve: boolean;
}

export const releaseEntries: readonly ReleaseEntry[] = data;

/** The files of Torviello Serve, as .github/workflows/release.yml names them. */
const SERVE_FILES = ["torviello-serve-linux-x86_64.tar.gz", "torviello-serve-macos-arm64.tar.gz", "torviello-serve-windows-x86_64.zip"];

const holdsServe = (assets: unknown): boolean => {
  const names = new Set(Array.isArray(assets) ? assets.map((asset) => asset?.name) : []);
  return SERVE_FILES.every((file) => names.has(file));
};

/** The release on GitHub, with its downloads. */
export const releaseUrl = (version: string): string => `${links.githubReleases}/tag/v${version}`;

/** The notes of one release on the site's own releases page (LP-24). */
export const notesHref = (version: string): string => `${links.releases}#v${version}`;

export const formatDate = (date: string): string =>
  new Intl.DateTimeFormat("en-GB", { day: "numeric", month: "long", year: "numeric", timeZone: "UTC" }).format(new Date(date));

const plain = (markdown: string): string =>
  markdown.replace(/\[([^\]]*)\]\([^)]*\)/g, "$1").replace(/[*`]/g, "").replace(/\s+/g, " ").trim();

/** The features, fixes and speed-ups of the engine and its deployment, as sentences. */
function engineChanges(notes: string): string[] {
  const titles = notes.matchAll(/^\* (?:feat|fix|perf)\((?:engine|serve)\)!?: (.+) by @\S+ in https:\S+$/gm);
  return [...titles].slice(0, 3).map(([, title]) => {
    const text = plain(title!.replace(/ \(ticket \d+\)$/, ""));
    return text.charAt(0).toUpperCase() + text.slice(1);
  });
}

function describe(body: string): Omit<ReleaseEntry, "version" | "date" | "serve"> {
  const text = body.replace(/\r\n/g, "\n");
  const changes = text.match(/^\* .+ in https:\/\/github\.com\/\S+\/pull\/\d+$/gm)?.length ?? 0;
  const written = text.split(/^## What's Changed/m)[0]!;
  const heading = /^## (.+)\n+((?![#|>`*-]).+(?:\n.+)*)?/m.exec(written);
  // A last sentence that ends in a colon introduces a block the log does not show.
  const summary = plain(heading?.[2] ?? "").replace(/(^|(?<=[.!?]) )[^.!?]*:$/, "");
  const title = plain(heading?.[1] ?? "");
  return { title, summary, highlights: title ? [] : engineChanges(text), changes };
}

/** Check an answer of the GitHub releases API and keep what the log shows. */
export function parseReleases(raw: unknown): ReleaseEntry[] {
  if (!Array.isArray(raw)) throw new Error("releases: the answer is not a list");
  const entries = raw
    .filter((release) => !release.draft && !release.prerelease)
    .map((release): ReleaseEntry => {
      const version = /^v(\d+\.\d+\.\d+)$/.exec(String(release.tag_name))?.[1];
      if (!version) throw new Error(`releases: unexpected tag ${JSON.stringify(release.tag_name)}`);
      const date = /^(\d{4}-\d{2}-\d{2})T/.exec(String(release.published_at))?.[1];
      if (!date) throw new Error(`releases: v${version} has no publication date`);
      return { version, date, ...describe(String(release.body ?? "")), serve: holdsServe(release.assets) };
    });
  if (entries.length === 0) throw new Error("releases: no published release found");
  return entries.sort((a, b) => b.version.localeCompare(a.version, "en", { numeric: true }));
}
