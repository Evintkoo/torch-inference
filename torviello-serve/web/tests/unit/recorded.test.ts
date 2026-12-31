// Copyright (c) 2026 Torviello.
// What the real server answered (recorded and kept current by
// ../../../tests/integration/answers.rs), held against the contract and against
// what the page accepts. The fake server of the other tests cannot do that.
import { expect, test } from "bun:test";

import * as shapes from "../../src/shapes";

const here = (path: string) => Bun.file(new URL(path, import.meta.url));
const answers: Record<string, unknown[]> = await here("../../../tests/fixtures/answers.json").json();
const contract = Bun.YAML.parse(await here("../../../contracts/openapi.yaml").text()) as { components: { schemas: Record<string, Schema> } };

interface Schema {
  $ref?: string;
  type?: string | string[];
  enum?: unknown[];
  required?: string[];
  properties?: Record<string, Schema>;
  items?: Schema;
  additionalProperties?: boolean | Schema;
}

const CALLS = {
  status: ["Status", shapes.status],
  models: ["Models", shapes.models],
  requests: ["Requests", shapes.requests],
  activity: ["Activity", shapes.activity],
  logs: ["Logs", shapes.logs],
  settings: ["SettingsAnswer", shapes.settings],
} as const;

const named = (schema: Schema): Schema => (schema.$ref ? named(contract.components.schemas[schema.$ref.split("/").at(-1)!]!) : schema);
const kinds = (schema: Schema): string[] => [schema.type ?? []].flat();

/** Where `value` is not what the contract says. */
function wrong(value: unknown, given: Schema, at: string): string[] {
  const schema = named(given);
  const kind = value === null ? "null" : Array.isArray(value) ? "array" : typeof value;
  const allowed = kinds(schema);
  const fits = !allowed.length || allowed.includes(kind) || (kind === "number" && allowed.includes("integer") && Number.isInteger(value));
  if (!fits) return [`${at} is ${kind}, not ${allowed.join(" or ")}`];
  if (schema.enum && !schema.enum.includes(value)) return [`${at} is ${value}`];
  if (kind === "array") return (value as unknown[]).flatMap((one, i) => wrong(one, schema.items ?? {}, `${at}[${i}]`));
  if (kind !== "object") return [];
  const fields = value as Record<string, unknown>;
  const missing = (schema.required ?? []).filter((name) => !(name in fields)).map((name) => `${at}.${name} is missing`);
  return missing.concat(
    Object.entries(fields).flatMap(([name, one]) => {
      const known = schema.properties?.[name] ?? (typeof schema.additionalProperties === "object" ? schema.additionalProperties : undefined);
      if (known) return wrong(one, known, `${at}.${name}`);
      return schema.properties ? [`${at}.${name} is not in the contract`] : [];
    }),
  );
}

/** Every field the contract lets be null, as a way down to it. */
function optional(given: Schema, way: string[] = []): string[][] {
  const schema = named(given);
  const own = kinds(schema).includes("null") ? [way] : [];
  const under = Object.entries(schema.properties ?? {}).flatMap(([name, one]) => optional(one, [...way, name]));
  return [...own, ...under, ...(schema.items ? optional(schema.items, [...way, "[]"]) : [])];
}

/** `value` with `null` at the end of `way`; undefined when the way is not in it. */
function without(value: unknown, [step, ...rest]: string[]): unknown {
  if (step === undefined) return null;
  if (typeof value !== "object" || value === null) return undefined;
  if (step === "[]") {
    const all = value as unknown[];
    for (const [i, one] of all.entries()) {
      const changed = without(one, rest);
      if (changed !== undefined) return all.with(i, changed);
    }
    return undefined;
  }
  if (!(step in value)) return undefined;
  const changed = without((value as Record<string, unknown>)[step], rest);
  return changed === undefined ? undefined : { ...value, [step]: changed };
}

for (const [call, [schema, fits]] of Object.entries(CALLS)) {
  const all = answers[call]!;
  const root: Schema = { $ref: `#/components/schemas/${schema}` };

  test(`${call}: what the server answered is what the contract says, and the page reads it`, () => {
    for (const answer of all) {
      expect(wrong(answer, root, call)).toEqual([]);
      expect(fits(answer)).toBe(true);
    }
  });

  test(`${call}: the page reads null wherever the contract allows it`, () => {
    const refused = optional(root).filter((way) => {
      const changed = all.map((answer) => without(answer, way)).find((one) => one !== undefined);
      // a field no recorded answer holds is as bad as one the page refuses
      return changed === undefined || !fits(changed);
    });
    expect(refused.map((way) => way.join("."))).toEqual([]);
  });
}
