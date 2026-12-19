// Copyright (c) 2026 Torviello.
// The shapes the docs plugin hands to the docs pages (virtual:docs-site) and to
// the search box (virtual:docs-search).
export interface DocsHeading {
  depth: number;
  id: string;
  text: string;
}

export interface DocsPageMeta {
  /** Output path under /docs/, e.g. "adr/0001-x.html" ("index.html" is the root). */
  out: string;
  title: string;
  navTitle: string;
  section: string | null;
  headings: readonly DocsHeading[];
}

export interface DocsSiteData {
  pages: readonly DocsPageMeta[];
}

export interface DocsSearchEntry {
  out: string;
  title: string;
  section: string | null;
  text: string;
}
