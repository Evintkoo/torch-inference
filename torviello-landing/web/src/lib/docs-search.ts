// Copyright (c) 2026 Torviello.
// The docs search: a small scorer over a prebuilt index. A title hit weighs
// more than a body hit; every query word must appear somewhere in the page.
import type { DocsSearchEntry } from "../content/docs-types";

export interface SearchHit {
  entry: DocsSearchEntry;
  snippet: string;
}

const words = (query: string): string[] => query.toLowerCase().split(/[^a-z0-9_.\-/]+/).filter((w) => w.length > 1);

export function searchDocs(entries: readonly DocsSearchEntry[], query: string, limit = 8): SearchHit[] {
  const terms = words(query);
  if (terms.length === 0) return [];
  const scored: Array<{ hit: SearchHit; score: number }> = [];
  for (const entry of entries) {
    const title = entry.title.toLowerCase();
    const text = entry.text.toLowerCase();
    let score = 0;
    let matched = true;
    for (const term of terms) {
      const inTitle = title.includes(term);
      const inText = text.includes(term);
      if (!inTitle && !inText) {
        matched = false;
        break;
      }
      score += (inTitle ? 10 : 0) + (inText ? 1 + Math.min(5, text.split(term).length - 1) : 0);
    }
    if (!matched) continue;
    const at = Math.max(0, text.indexOf(terms[0]!));
    const start = Math.max(0, at - 50);
    const snippet = (start > 0 ? "…" : "") + entry.text.slice(start, start + 140).trim() + (start + 140 < entry.text.length ? "…" : "");
    scored.push({ hit: { entry, snippet }, score });
  }
  return scored.sort((a, b) => b.score - a.score).slice(0, limit).map((s) => s.hit);
}
