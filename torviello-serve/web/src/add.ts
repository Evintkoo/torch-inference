// Copyright (c) 2026 Torviello.
// The "Add your own" answers: the lines shown, and the form sent, which holds
// exactly what the lines say.
import { MOST_CLASSES, type Facts, type From, type Told } from "./facts";

export const SOURCES: Record<From, string> = {
  file: "Read from the file",
  config: "Read from its config files",
  guess: "Our guess, the usual for this kind of model",
  you: "Changed by you",
};

export interface Line {
  text: string;
  note: string;
  guess: boolean;
}

const count = (n: number) => n.toLocaleString("en-US");

export function lines(f: Facts, names: Told<string[]> | null): Line[] {
  const from = (text: string, source: From): Line => ({ text, note: SOURCES[source], guess: source === "guess" });
  const line = (text: string, told: Told<unknown>): Line => from(text, told.from);
  const { resize_shorter: shorter, image_mean: mean, image_std: deviation } = f.prep.v;
  const imagenet = mean.join() === "0.485,0.456,0.406" && deviation.join() === "0.229,0.224,0.225";
  const colours = imagenet ? "ImageNet colour scaling"
    : mean.length ? `Colours scaled with mean ${mean.join(", ")} and deviation ${deviation.join(", ")}`
    : "Colours from 0 to 1";
  return [
    line(f.task.v === "detection" ? "Finds objects in a photo" : "Names what is in a photo", f.task),
    line(`Reads ${f.size.v} × ${f.size.v} pixels`, f.size),
    from(shorter ? `Shorter side to ${shorter}, then the middle ${f.size.v}` : "The whole photo, stretched to fit", f.prep.fit),
    from(colours, f.prep.colour),
    names ? line(`${count(names.v.length)} names: ${names.v.slice(0, 3).join(", ")}${names.v.length > 3 ? ", …" : ""}`, names)
      : f.classes
        ? { text: `${count(f.classes)} answers without names`, note: "They will show as Class 1, Class 2 and so on.", guess: false }
        : { text: "The file does not say how many answers it gives", note: "Add the names below.", guess: false },
  ];
}

/** What is sent as names; null while there is nothing to send. */
export function labels(f: Facts, names: Told<string[]> | null): string[] | null {
  if (names) return names.v;
  return f.classes && f.classes <= MOST_CLASSES ? Array.from({ length: f.classes }, (_, i) => `Class ${i + 1}`) : null;
}

export function importForm(file: File, name: string, f: Facts, names: string[]): FormData {
  const form = new FormData();
  form.set("file", file, file.name);
  form.set("name", name);
  form.set("task", f.task.v);
  form.set("size", String(f.size.v));
  form.set("preparation", JSON.stringify(f.prep.v));
  form.set("labels", names.join("\n"));
  return form;
}

