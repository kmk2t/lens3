/** What an image is, from its first bytes. Its name and its MIME type may say something else. */
export function imageType(b: Uint8Array): string {
  const starts = (at: number, text: string) =>
    [...text].every((c, i) => b[at + i] === c.charCodeAt(0));
  if (starts(1, "PNG")) return "png";
  if (b[0] === 0xff && b[1] === 0xd8) return "jpeg";
  if (starts(8, "WEBP")) return "webp";
  if (starts(1, "KTX 20")) return "ktx2";
  // Also moving ones, and those that only say further on that they are AVIF
  if (starts(4, "ftyp") && /avi[fs]/.test(String.fromCharCode(...b.subarray(8, 64)))) return "avif";
  if (starts(0, "GIF8")) return "gif";
  if (starts(0, "BM")) return "bmp";
  return "";
}

/**
 * How many pixels a PNG, JPEG or GIF says it has, or 0 when it does not say. A file of a few KB can
 * say 30000 × 30000, and a browser then works on it for seconds. image-size.ts has the other kinds.
 */
export function pixelsOf(b: Uint8Array, type: string): number {
  const view = new DataView(b.buffer, b.byteOffset, b.byteLength);
  const u16 = (at: number, little = false) => (at + 2 <= b.length ? view.getUint16(at, little) : 0);
  const u32 = (at: number) => (at + 4 <= b.length ? view.getUint32(at) : 0);
  if (type === "gif") return u16(6, true) * u16(8, true);
  if (type === "png") {
    // Apple's PNGs have a chunk of their own before the size.
    const at = u32(12) === 0x43674249 ? 20 + u32(8) : 8;
    return u32(at) === 13 && u32(at + 4) === 0x49484452 ? u32(at + 8) * u32(at + 12) : 0;
  }
  if (type !== "jpeg") return 0;
  // The size is in the first "start of frame", after segments that say their length.
  for (let at = 2; b[at] === 0xff; ) {
    const kind = b[at + 1] ?? 0;
    const frame = kind >= 0xc0 && kind <= 0xcf && ![0xc4, 0xc8, 0xcc].includes(kind);
    if (frame) return u16(at + 5) * u16(at + 7);
    // Some bytes only fill, and some marks have no length.
    if (kind === 0xff) at += 1;
    else if (kind === 1 || (kind >= 0xd0 && kind <= 0xd7)) at += 2;
    else if (u16(at + 2) < 2) break;
    else at += 2 + u16(at + 2);
  }
  return 0;
}
