// Copyright (c) 2026 Torviello.
// The same request as code, to run in the picture's folder: a POSIX shell, then
// Python with requests, then JavaScript in Bun or Node.
import type { Task } from "./api";

/** What the sample photo is called, here and in a folder it is saved to. */
export const SAMPLE = "sample-team.jpg";

export const LANGUAGES = [
  { id: "curl", label: "curl" },
  { id: "python", label: "Python" },
  { id: "javascript", label: "JavaScript" },
] as const;

export type Language = (typeof LANGUAGES)[number]["id"];

const route = (task: Task) => (task === "classification" ? ["classify", "images"] : ["detect", "image"]) as [string, string];
const shell = (word: string) => (/^[\w./:-]+$/.test(word) ? word : `'${word.replaceAll("'", `'\\''`)}'`);
// a JSON string is also a string in Python and in JavaScript. A quote in an
// upload's name is written as %22, as browsers do; not every runtime does it.
const quoted = (word: string) => JSON.stringify(word);

/** `from` is where the shell call first fetches the file; empty for a file the person has. */
export function codeFor(language: Language, task: Task, model: string, file: string, origin: string, from = ""): string {
  const [path, field] = route(task);
  const url = `${origin}/engine/${path}`;
  if (language === "curl") {
    // curl reads the quoted form of the name, so ; and , stay part of it
    const name = file.replace(/["\\]/g, "\\$&");
    const call = [`curl -F ${shell(`${field}=@"${name}"`)}`, `-F model_id=${shell(model)}`, shell(url)].join(" \\\n  ");
    return from ? `curl -sSf -o ${shell(file)} ${shell(from)} &&\n${call}` : call;
  }
  if (language === "python") {
    return `import json
import sys

import requests

with open(${quoted(file)}, "rb") as photo:
    response = requests.post(
        ${quoted(url)},
        files={${quoted(field)}: (${quoted(file)}, photo)},
        data={"model_id": ${quoted(model)}},
    )
json.dump(response.json()["data"], sys.stdout, indent=2)`;
  }
  return `import { readFile } from "node:fs/promises";

const form = new FormData();
form.append(${quoted(field)}, new Blob([await readFile(${quoted(file)})]), ${quoted(file.replaceAll('"', "%22"))});
form.append("model_id", ${quoted(model)});

const response = await fetch(${quoted(url)}, { method: "POST", body: form });
process.stdout.write(JSON.stringify((await response.json()).data, null, 2));`;
}
