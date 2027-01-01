// Copyright (c) 2026 Torviello.
// A grey JPEG written by hand whose header declares any size. Its data is a few
// bytes, so a size the browser cannot open costs no memory.

export function declaredJpeg(width: number, height: number): Uint8Array<ArrayBuffer> {
  const segment = (marker: number, body: number[]) => [0xff, marker, (body.length + 2) >> 8, (body.length + 2) & 255, ...body];
  // one code, one bit long, for "no difference" and for "end of block"
  const table = (kind: number) => segment(0xc4, [kind, 1, ...new Array(15).fill(0), 0]);
  return new Uint8Array([
    0xff, 0xd8,
    ...segment(0xdb, [0, ...new Array(64).fill(1)]),
    ...segment(0xc0, [8, height >> 8, height & 255, width >> 8, width & 255, 1, 1, 0x11, 0]),
    ...table(0x00),
    ...table(0x10),
    ...segment(0xda, [1, 1, 0x00, 0, 63, 0]),
    ...new Array(16).fill(0),
    0xff, 0xd9,
  ]);
}
