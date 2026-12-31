// Copyright (c) 2026 Torviello.
// Text from elsewhere, so that it reads as it is: a control character becomes
// its picture, and a character that turns the reading order or cannot be seen
// is written as its number.

const HIDDEN = /[\u0080-\u009f\u061c\u200b-\u200f\u2028-\u202e\u2060-\u2069\ufeff]/g;

export const visible = (text: string): string =>
  text
    .replace(/[\u0000-\u001f\u007f]/g, (c) => (c === "\t" ? c : String.fromCharCode(c === "\u007f" ? 0x2421 : 0x2400 + c.charCodeAt(0))))
    .replace(HIDDEN, (c) => `[U+${c.charCodeAt(0).toString(16).toUpperCase().padStart(4, "0")}]`);
