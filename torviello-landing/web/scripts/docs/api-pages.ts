/* Copyright (c) 2026 Torviello. */
/**
 * The API reference and the API contract as docs pages (LP-24). Both are
 * written from the engine's OpenAPI document at build time, so they never say
 * anything the contract does not.
 */
import { releaseEntries } from "../../src/content/releases";

type Json = Record<string, any>;

export interface ApiPages {
  /** What a developer calls: every route with its input and its answers. */
  reference: string;
  /** What both sides agreed on: every data shape, the errors and the full document. */
  contract: string;
  /** The contract page without the full document, for the search index. */
  contractText: string;
}

/** Contract text as Markdown text: links become code, markup characters are escaped. */
const words = (text = ""): string =>
  text
    .trim()
    .split(/(`[^`]+`|https?:\/\/\S+[^\s.,;)])/)
    .map((part, i) => (i % 2 ? (part.startsWith("`") ? part : `\`${part}\``) : part.replace(/([\\`*_{}[\]<>|~])/g, "\\$1")))
    .join("");
const cell = (text: string): string => text.replace(/\s*\n\s*/g, " ");
const code = (text: unknown): string => `\`${String(text)}\``;
const refName = (ref: string): string => ref.split("/").at(-1)!;

const table = (head: string[], rows: string[][]): string =>
  rows.length === 0 ? "" : `| ${head.join(" | ")} |\n|${head.map(() => "---").join("|")}|\n${rows.map((row) => `| ${row.map(cell).join(" | ")} |`).join("\n")}\n`;

export function apiPages(
  document: Json,
  source: string,
  released: readonly string[] = releaseEntries.map((release) => release.version),
): ApiPages {
  const { schemas, responses } = document.components as Json;
  const deref = (node: Json): Json => {
    if (!node.$ref) return node;
    // A JSON pointer (RFC 6901): ~1 is a slash, ~0 a tilde.
    const keys = (node.$ref as string).split("/").slice(1).map((key) => key.replaceAll("~1", "/").replaceAll("~0", "~"));
    const found = keys.reduce<Json | undefined>((at, key) => at?.[key], document);
    if (!found) throw new Error(`openapi: ${node.$ref} resolves nowhere`);
    return deref(found);
  };

  /** A schema in a few words; a named one links to its table on the contract page. */
  function kind(schema: Json, page: string): string {
    if (schema.$ref) return `[${refName(schema.$ref)}](${page}#${refName(schema.$ref).toLowerCase()})`;
    for (const key of ["allOf", "oneOf", "anyOf"]) {
      if (schema[key]) return schema[key].map((one: Json) => kind(one, page)).join(key === "allOf" ? " with " : " or ");
    }
    if (schema.type === "array") return `list of ${kind(schema.items ?? {}, page)}`;
    if (schema.properties) return `object: ${Object.entries(schema.properties as Json).map(([name, one]) => `${code(name)} ${kind(one, page)}`).join(", ")}`;
    if (schema.format === "binary") return "bytes";
    return words(Array.isArray(schema.type) ? schema.type.join(" or ") : (schema.type ?? "any value"));
  }

  /** Limits and defaults, then the contract's own description. */
  function notes(schema: Json): string {
    const s = schema.type === "array" ? { ...schema.items, ...schema } : schema;
    const parts = [
      s.enum && `One of ${s.enum.map(code).join(", ")}.`,
      s.const !== undefined && `Always ${code(s.const)}.`,
      s.default !== undefined && `Default ${code(s.default)}.`,
      s.minimum !== undefined && `At least ${s.minimum}.`,
      s.maximum !== undefined && `At most ${s.maximum}.`,
      s.maxLength !== undefined && `At most ${s.maxLength} characters.`,
      s.minItems !== undefined && `At least ${s.minItems} ${s.minItems === 1 ? "item" : "items"}.`,
      s.maxItems !== undefined && `At most ${s.maxItems} items.`,
      s.format && s.format !== "binary" && `Format ${code(s.format)}.`,
      words(schema.description),
    ];
    return parts.filter(Boolean).join(" ");
  }

  function fields(schema: Json, page: string): string {
    const parts: Json[] = schema.allOf ? schema.allOf.map(deref) : [deref(schema)];
    const required = new Set(parts.flatMap((part) => part.required ?? []));
    return table(
      ["Field", "Type", "Required", "Notes"],
      parts.flatMap((part) => Object.entries((part.properties ?? {}) as Json)).map(([name, one]) => [
        code(name), kind(one, page), required.has(name) ? "yes" : "no", notes(one),
      ]),
    );
  }

  const CONTRACT = "api-contract.html";
  const body = (content: Json): string => {
    const parts = Object.entries(content).filter(([, media]) => (media as Json).schema);
    const others = Object.entries(content).filter(([, media]) => !(media as Json).schema);
    const described = parts.map(([type, media]) => {
      const schema = (media as Json).schema as Json;
      return `Body, ${code(type)}, ${kind(schema, CONTRACT)}:\n\n${fields(schema, CONTRACT)}`;
    });
    if (others.length > 0) {
      described.push(`Also accepted: ${others.map(([type, media]) => `${code(type)} (${code((media as Json)["x-protobuf-message"])})`).join(", ")}.\n`);
    }
    return described.join("\n");
  };

  function route(path: string, method: string, op: Json): string {
    const open = (op.security ?? document.security).length === 0;
    const params = [...(document.paths[path].parameters ?? []), ...(op.parameters ?? [])].map(deref);
    const answers = Object.entries(op.responses as Json).sort(([a], [b]) => a.localeCompare(b)).map(([status, raw]) => {
      const answer = deref(raw);
      const content = Object.entries((answer.content ?? {}) as Json).filter(([, media]) => (media as Json).schema);
      return [code(status), words(answer.description), content.map(([type, media]) => `${code(type)} ${kind((media as Json).schema, CONTRACT)}`).join("; ")];
    });
    return [
      `### ${method.toUpperCase()} ${path.replace(/[{}]/g, "\\$&")}`,
      words(op.summary),
      words(op.description),
      open ? "No token needed." : "Needs a bearer token.",
      table(["Parameter", "In", "Required", "Type", "Notes"], params.map((p) => [code(p.name), p.in, p.required ? "yes" : "no", kind(p.schema, CONTRACT), [notes(p.schema), words(p.description)].filter(Boolean).join(" ")])),
      op.requestBody ? body(deref(op.requestBody).content) : "",
      table(["Status", "Meaning", "Answer"], answers),
    ].filter(Boolean).join("\n\n");
  }

  const METHODS = ["get", "post", "put", "patch", "delete"];
  const operations = Object.entries(document.paths as Json).flatMap(([path, item]) =>
    METHODS.filter((method) => item[method]).map((method) => ({ tag: item[method].tags[0] as string, text: route(path, method, item[method]) })),
  );
  const tags = (document.tags as Json[]).map((tag) => tag.name as string);
  const untagged = operations.find((op) => !tags.includes(op.tag));
  if (untagged) throw new Error(`openapi: the tag ${untagged.tag} is not declared`);

  const { version, summary, description } = document.info as Json;
  // The site is built from main, whose contract can be ahead of every release.
  const unreleased =
    released.length > 0 && String(version).localeCompare(released[0]!, "en", { numeric: true }) > 0
      ? `Version ${version} is not released yet. The newest release is ${released[0]}, and what was added since is not in its download.`
      : "";
  const reference = [
    "# API reference",
    `${words(summary)} This page describes version ${version} and is written from the [API contract](${CONTRACT}).`,
    ...(unreleased ? [unreleased] : []),
    `## Before you call`,
    `The engine listens on ${code(document.servers[0].url)} by default. Send ${code("Authorization: Bearer <token>")} on every route that needs a token. ${words(deref({ ...document.components.securitySchemes.bearerAuth }).description)}`,
    ...tags.flatMap((tag) => {
      const own = operations.filter((op) => op.tag === tag);
      return own.length === 0 ? [] : [`## ${tag}`, ...own.map((op) => op.text)];
    }),
  ].join("\n\n");

  const aliases = Object.values(document).find((part) => part?.aliases) as Json | undefined;
  const contractText = [
    "# API contract",
    `The agreement between the engine and the programs that call it: every data shape and every error, for version ${version}. The engine's tests check it against this document. For the routes, read the [API reference](api-reference.html).`,
    unreleased,
    `<p><a href="openapi.yaml" download>Download openapi.yaml</a></p>`,
    "## What it covers",
    words(description),
    ...(aliases ? ["## Versioned paths", words(aliases.alias_rule), table(["Versioned path", "Same as"], Object.entries(aliases.aliases as Json).map(([from, to]) => [code(from), code(to)]))] : []),
    "## Errors",
    `Every failure answers with ${kind({ $ref: "#/components/schemas/ErrorEnvelope" }, "")}.`,
    table(["Error", "Meaning"], Object.entries(responses as Json).map(([name, one]) => [code(name), words(one.description)])),
    "## Data shapes",
    ...Object.entries(schemas as Json).flatMap(([name, schema]) => [`### ${name}`, words(schema.description), fields(schema, "") || `${kind(schema, "")}. ${notes({ ...schema, description: undefined })}`]),
  ].filter(Boolean).join("\n\n");

  return { reference, contractText, contract: `${contractText}\n\n## The full document\n\n\`\`\`yaml\n${source.trimEnd()}\n\`\`\`\n` };
}
