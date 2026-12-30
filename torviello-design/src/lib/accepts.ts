// Copyright (c) 2026 Torviello.
// The rule of a file input's `accept` attribute, for files that arrive by drop.
export function accepts(accept: string, file: File): boolean {
  const name = file.name.toLowerCase();
  const rules = accept.split(",").map((rule) => rule.trim().toLowerCase()).filter(Boolean);
  return rules.length === 0 || rules.some((rule) => {
    if (rule.startsWith(".")) return name.endsWith(rule);
    if (rule.endsWith("/*")) return file.type.startsWith(rule.slice(0, -1));
    return file.type === rule;
  });
}
