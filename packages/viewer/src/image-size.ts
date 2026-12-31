/**
 * Like `pixelsOf`, for the kinds of images that few models have: WebP, BMP, AVIF and HEIC. It has
 * nothing in common with image-type.ts, so that a page loads it only for those.
 */
export function pixelsOfOther(b: Uint8Array, type: string): number {
  const view = new DataView(b.buffer, b.byteOffset, b.byteLength);
  const u16 = (at: number, little = false) => (at + 2 <= b.length ? view.getUint16(at, little) : 0);
  const u32 = (at: number, little = false) => (at + 4 <= b.length ? view.getUint32(at, little) : 0);
  if (type === "webp") {
    const kind = b[15];
    // "VP8X", "VP8L" and "VP8 "
    if (kind === 0x58) return ((u32(23, true) >>> 8) + 1) * ((u32(26, true) >>> 8) + 1);
    const bits = u32(21, true);
    if (kind === 0x4c) return ((bits & 0x3fff) + 1) * (((bits >>> 14) & 0x3fff) + 1);
    return (u16(26, true) & 0x3fff) * (u16(28, true) & 0x3fff);
  }
  if (type === "bmp") {
    if (u32(14, true) === 12) return u16(18, true) * u16(20, true);
    // Below 0 when the first row is the one at the top
    return Math.abs((u32(18, true) | 0) * (u32(22, true) | 0));
  }
  // "ftyp": AVIF, and the HEIC that Safari opens
  if (u32(4) === 0x66747970) {
    /** The largest in the boxes between two places. Every image in it has one, and every track. */
    const most = (at: number, end: number): number => {
      let found = 0;
      while (at + 8 <= end) {
        const name = String.fromCharCode(...b.subarray(at + 4, at + 8));
        // 0 is "to the end", and 1 has a longer number after the name.
        const long = u32(at) === 1;
        const size = long ? u32(at + 8) * 2 ** 32 + u32(at + 12) : u32(at) || end - at;
        if (size < (long ? 16 : 8)) break;
        const body = at + (long ? 16 : 8);
        const next = Math.min(at + size, end);
        if (name === "ispe") found = Math.max(found, u32(body + 4) * u32(body + 8));
        if (name === "tkhd") found = Math.max(found, u16(next - 8) * u16(next - 4));
        if (/^(meta|iprp|ipco|moov|trak)$/.test(name))
          found = Math.max(found, most(name === "meta" ? body + 4 : body, next));
        at = next;
      }
      return found;
    };
    // Every one of these has to say it.
    return most(0, b.length) || Number.POSITIVE_INFINITY;
  }
  return 0;
}
