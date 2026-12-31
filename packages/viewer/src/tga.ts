/** What browsers do not read. Old models often have such images. Throws when it is broken. */
export function readTga(bytes: Uint8Array): ImageData {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const kind = view.getUint8(2);
  const palette = view.getUint8(1) === 1;
  const colors = view.getUint16(5, true);
  const [width, height] = [view.getUint16(12, true), view.getUint16(14, true)];
  const [depth, about] = [view.getUint8(16), view.getUint8(17)];
  const packed = kind > 8;
  const base = kind & 7;
  const bits = palette ? view.getUint8(7) : depth;
  const size = (bits + 7) >> 3;
  const gray = base === 3;
  const known = gray ? size === 1 : size > 1 && size < 5;
  if (!width || !height || !known || base < 1 || base > 3 || (base === 1) !== palette)
    throw new Error("this kind of TGA is not known");

  let at = 18 + view.getUint8(0);
  const start = at;
  if (palette) at += colors * size;
  // At most 128 points come out of one color.
  if (width * height > (bytes.length - at) * 128) throw new Error("the TGA ends too early");
  // Whether the fourth part says how clear the image is. Many programs leave it at 0 everywhere.
  const clear = (about & 15) > 0 && size === 4;
  const out = new ImageData(width, height);
  const [right, down] = [(about & 16) > 0, (about & 32) > 0];

  const color = (from: number): [number, number, number, number] => {
    const first = view.getUint8(from);
    if (gray) return [first, first, first, 255];
    if (size === 2) {
      const all = view.getUint16(from, true);
      const part = (shift: number) => Math.round((((all >> shift) & 31) * 255) / 31);
      return [part(10), part(5), part(0), 255];
    }
    const alpha = clear ? view.getUint8(from + 3) : 255;
    return [view.getUint8(from + 2), view.getUint8(from + 1), first, alpha];
  };
  const step = palette ? 1 : size;
  const next = () => {
    let from = at;
    if (palette) from = start + (view.getUint8(at) - view.getUint16(3, true)) * size;
    at += step;
    return color(from);
  };
  let seen = false;
  const put = (i: number, c: [number, number, number, number]) => {
    const [x, y] = [i % width, Math.floor(i / width)];
    seen ||= c[3] > 0;
    out.data.set(c, ((down ? y : height - 1 - y) * width + (right ? width - 1 - x : x)) * 4);
  };
  for (let i = 0; i < width * height; ) {
    const head = packed ? view.getUint8(at++) : 0;
    const count = Math.min((head & 127) + 1, width * height - i);
    const same = head > 127 ? next() : undefined;
    for (let k = 0; k < count; k++) put(i++, same ?? next());
  }
  if (!seen) for (let i = 3; i < out.data.length; i += 4) out.data[i] = 255;
  return out;
}
