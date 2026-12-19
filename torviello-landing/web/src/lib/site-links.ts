// Copyright (c) 2026 Torviello.
// Same-site links are written once, for the landing page at the site root.
// A page served `depth` levels below the root (/benchmark/ is 1, /docs/adr/x
// is 3) must climb back up; these helpers are the single place that does it.
import type { FooterColumn } from "../content/types";

export function fromRoot(href: string, depth: number): string {
  const up = "../".repeat(depth);
  if (href.startsWith("./")) return up + href.slice(2);
  if (href === "#download") return `${up}#download`;
  return href;
}

/** The footer with every same-site link climbed to the root. */
export function footerFromRoot<T extends { columns: readonly FooterColumn[] }>(
  footer: T,
  depth: number,
): T & { columns: FooterColumn[] } {
  return {
    ...footer,
    columns: footer.columns.map((column) => ({
      ...column,
      links: column.links.map((link) => ({ ...link, href: fromRoot(link.href, depth) })),
    })),
  };
}

/** Relative URL from one docs page to another, both given as output paths. */
export function relativeUrl(from: string, to: string): string {
  const fromDirs = from.split("/").slice(0, -1);
  const toParts = to.split("/");
  let shared = 0;
  while (shared < fromDirs.length && shared < toParts.length - 1 && fromDirs[shared] === toParts[shared]) shared += 1;
  return "../".repeat(fromDirs.length - shared) + toParts.slice(shared).join("/");
}
