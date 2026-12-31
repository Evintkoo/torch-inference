// Copyright (c) 2026 Torviello.
// Puts text on the clipboard and gives the words that say what happened.

export async function copy(text: string, done: string, refused: string): Promise<string> {
  try {
    await navigator.clipboard.writeText(text);
    return done;
  } catch {
    return refused;
  }
}
