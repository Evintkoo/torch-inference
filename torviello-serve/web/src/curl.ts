// Copyright (c) 2026 Torviello.
// The same request as a command, for a POSIX shell in the picture's folder.
import type { Task } from "./api";

const shell = (word: string) => (/^[\w./:-]+$/.test(word) ? word : `'${word.replaceAll("'", `'\\''`)}'`);

export function curlFor(task: Task, model: string, file: string, origin: string): string {
  const [route, field] = task === "classification" ? ["classify", "images"] : ["detect", "image"];
  // curl reads the quoted form of the name, so ; and , stay part of it
  const name = file.replace(/["\\]/g, "\\$&");
  return `curl -F ${shell(`${field}=@"${name}"`)} -F model_id=${shell(model)} ${origin}/engine/${route}`;
}
