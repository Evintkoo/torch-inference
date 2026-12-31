// Copyright (c) 2026 Torviello.
// Makes the file that is sent the file that is shown. The engine reads JPEG and
// PNG as stored and ignores the orientation tag, so a turned picture is redrawn
// upright, and a format it cannot read is redrawn as PNG. Everything else goes
// byte for byte.

export interface Prepared {
  /** Exactly what is sent and previewed. */
  file: File;
  /** Why it differs from the chosen file; empty when it does not. */
  note: string;
}

export const REFUSED = "This file is not a picture the app can read. Use a JPEG or PNG.";
export const TOO_LARGE = "This picture is too large for the browser to prepare. Use a smaller one.";

export function kindOf(data: Uint8Array): "jpeg" | "png" | "other" {
  if (data[0] === 0xff && data[1] === 0xd8 && data[2] === 0xff) return "jpeg";
  if ([0x89, 0x50, 0x4e, 0x47].every((byte, i) => data[i] === byte)) return "png";
  return "other";
}

/** The longest side the engine takes. */
const LONGEST = 8192;

/** Above this a picture that will not open is taken to be too large for the browser. */
const LARGE = 50_000_000;

/** The width and height a JPEG or PNG says it has; zeros when it does not say. */
export function sides(data: Uint8Array): [number, number] {
  const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
  try {
    if (kindOf(data) === "png") {
      return String.fromCharCode(...data.subarray(12, 16)) === "IHDR" ? [view.getUint32(16), view.getUint32(20)] : [0, 0];
    }
    for (let at = 2; view.getUint8(at) === 0xff && view.getUint8(at + 1) !== 0xda; at += 2 + view.getUint16(at + 2)) {
      const marker = view.getUint8(at + 1);
      // the start of a frame: C0 to CF, but for the three that are tables
      if (marker >= 0xc0 && marker <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(marker)) return [view.getUint16(at + 7), view.getUint16(at + 5)];
    }
  } catch {
    // cut short: it does not say
  }
  return [0, 0];
}

/** The Exif orientation, 1 to 8; 1 (upright) when there is none to read. */
export function orientation(data: Uint8Array): number {
  const view = new DataView(data.buffer, data.byteOffset, data.byteLength);
  const tag = (at: number, length: number) => String.fromCharCode(...data.subarray(at, at + length));
  try {
    if (kindOf(data) === "jpeg") {
      for (let at = 2; view.getUint8(at) === 0xff && view.getUint8(at + 1) !== 0xda; at += 2 + view.getUint16(at + 2)) {
        if (view.getUint8(at + 1) === 0xe1 && tag(at + 4, 6) === "Exif\0\0") return fromTiff(view, at + 10);
      }
    } else if (kindOf(data) === "png") {
      for (let at = 8; at < data.length; at += 12 + view.getUint32(at)) {
        if (tag(at + 4, 4) === "eXIf") return fromTiff(view, at + 8);
      }
    }
  } catch {
    // a length that points past the end: nothing to read
  }
  return 1;
}

function fromTiff(view: DataView, start: number): number {
  const little = view.getUint16(start) === 0x4949;
  const list = start + view.getUint32(start + 4, little);
  for (let i = 0; i < view.getUint16(list, little); i++) {
    const entry = list + 2 + i * 12;
    if (view.getUint16(entry, little) !== 0x0112) continue;
    const value = view.getUint16(entry + 8, little);
    return value >= 1 && value <= 8 ? value : 1;
  }
  return 1;
}

async function redraw(
  source: File, type: "image/jpeg" | "image/png", unread: string,
): Promise<{ blob: Blob; smaller: boolean }> {
  // colours are left as stored, as the engine leaves them
  const bitmap = await createImageBitmap(source, {
    imageOrientation: "from-image", colorSpaceConversion: "none", premultiplyAlpha: "none",
  }).catch(() => {
    throw new Error(unread);
  });
  // from here on the picture was read, so what fails is its size
  const canvas = document.createElement("canvas");
  const scale = Math.min(1, LONGEST / Math.max(bitmap.width, bitmap.height));
  [canvas.width, canvas.height] = [Math.max(1, Math.round(bitmap.width * scale)), Math.max(1, Math.round(bitmap.height * scale))];
  const draw = canvas.getContext("2d");
  draw?.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  bitmap.close();
  const blob = draw && (await new Promise<Blob | null>((done) => canvas.toBlob(done, type, 0.95)));
  if (!blob) throw new Error(TOO_LARGE);
  return { blob, smaller: scale < 1 };
}

/** Room for the form around the picture in a request. */
const FORM = 4096;

/** `most` gives the largest request the engine takes, in bytes. */
export async function prepare(source: File, most: () => Promise<number>): Promise<Prepared> {
  const data = new Uint8Array(await source.arrayBuffer());
  const kind = kindOf(data);
  const [width, height] = kind === "other" ? [0, 0] : sides(data);
  const turned = kind !== "other" && orientation(data) !== 1;
  // asked only for a picture that could be over it: the limit is 1 MB at least
  let limit: number | undefined;
  const over = async (size: number) => size > (1 << 20) - FORM && size > (limit ??= await most()) - FORM;
  const asIs = kind !== "other" && !turned && Math.max(width, height) <= LONGEST;
  if (asIs && !(kind === "png" && (await over(source.size)))) return { file: source, note: "" };
  const type = kind === "jpeg" ? "image/jpeg" : "image/png";
  // a JPEG or PNG that cannot be opened is broken, unless it says it is very large
  const unread = width * height > LARGE ? TOO_LARGE : REFUSED;
  let { blob, smaller } = await redraw(source, type, unread);
  // a PNG keeps every pixel, and may stay too large to be taken
  const lossy = type === "image/png" && (await over(blob.size));
  if (lossy) ({ blob, smaller } = await redraw(source, "image/jpeg", unread));
  const how = kind === "other" && !lossy ? "converted" : turned ? "upright" : "smaller";
  const file = new File([blob], `${source.name.replace(/\.[^.]*$/, "")}-${how}.${blob.type === "image/png" ? "png" : "jpg"}`, { type: blob.type });
  const why = [
    kind === "other" ? "This picture is not a JPEG or PNG, so it was converted before sending." : "",
    turned ? "This picture was stored turned, so it was turned upright before sending." : "",
    smaller ? `This picture has a side over ${LONGEST} pixels, so it was made smaller before sending.` : "",
    lossy ? `As a PNG this picture is larger than the ${limit! >> 20} MB the engine takes, so it was sent as JPEG.` : "",
  ];
  return { file, note: why.filter(Boolean).join(" ") };
}
