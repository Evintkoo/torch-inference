/* Copyright (c) 2026 Torviello. */
/**
 * Parse `SUMMARY.md` (the table of contents the docs unit already maintains
 * for mdBook) into ordered sections of pages. The format is the mdBook one:
 * a leading `[Title](file.md)` line for the introduction, `# Section` headings
 * and `- [Title](file.md)` list items. Nested items are kept flat: the
 * sidebar groups by section, not by depth.
 */
export interface SummaryEntry {
  title: string;
  /** Path of the Markdown file, relative to the docs directory, POSIX. */
  path: string;
}

export interface SummarySection {
  /** Null for the unlabelled introduction at the top. */
  title: string | null;
  entries: SummaryEntry[];
}

const ENTRY = /^\s*(?:[-*]\s+)?\[([^\]]+)\]\(([^)\s]+\.md)\)\s*$/;
const SECTION = /^#\s+(.+?)\s*$/;

export function parseSummary(source: string): SummarySection[] {
  const sections: SummarySection[] = [];
  let current: SummarySection = { title: null, entries: [] };
  for (const line of source.split("\n")) {
    const section = SECTION.exec(line);
    if (section) {
      // The file's own title ("# Summary") is not a navigation section.
      if (section[1] === "Summary") continue;
      if (current.entries.length > 0) sections.push(current);
      current = { title: section[1]!, entries: [] };
      continue;
    }
    const entry = ENTRY.exec(line);
    if (entry) current.entries.push({ title: entry[1]!, path: entry[2]!.replace(/^\.\//, "") });
  }
  if (current.entries.length > 0) sections.push(current);
  return sections;
}
