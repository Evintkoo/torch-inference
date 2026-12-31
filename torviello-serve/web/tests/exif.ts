// Copyright (c) 2026 Torviello.
// Puts an orientation tag into a real JPEG or PNG, as a camera would.

function tiff(value: number, little: boolean): Uint8Array {
  const data = new DataView(new ArrayBuffer(26));
  data.setUint16(0, little ? 0x4949 : 0x4d4d);
  data.setUint16(2, 42, little);
  data.setUint32(4, 8, little);
  data.setUint16(8, 1, little);
  data.setUint16(10, 0x0112, little);
  data.setUint16(12, 3, little);
  data.setUint32(14, 1, little);
  data.setUint16(18, value, little);
  return new Uint8Array(data.buffer);
}

const join = (...parts: (Uint8Array | number[])[]) => new Uint8Array(parts.flatMap((part) => [...part]));
const ascii = (text: string) => [...text].map((c) => c.charCodeAt(0));

export function jpegWith(jpeg: Uint8Array, value: number, little = true): Uint8Array<ArrayBuffer> {
  const body = join(ascii("Exif"), [0, 0], tiff(value, little));
  return join(jpeg.subarray(0, 2), [0xff, 0xe1, 0, body.length + 2], body, jpeg.subarray(2));
}

export function pngWith(png: Uint8Array, value: number, little = true): Uint8Array<ArrayBuffer> {
  const body = join(ascii("eXIf"), tiff(value, little));
  const crc = new DataView(new ArrayBuffer(4));
  crc.setUint32(0, Bun.hash.crc32(body));
  // after the signature and the 25 bytes of IHDR, or right after the signature in a stub
  const at = png.length > 33 ? 33 : 8;
  return join(png.subarray(0, at), [0, 0, 0, body.length - 4], body, new Uint8Array(crc.buffer), png.subarray(at));
}
