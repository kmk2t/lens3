// Imports nothing: a module shared with the viewer becomes its own file, which every visitor loads.
const failure = (code: "read" | "format" | "truncated" | "too-large" | "broken", why: string) =>
  new Error(`${code}: ${why}`);

export interface Picture {
  width: number;
  height: number;
  rgbe: Uint8Array;
}

export async function pictureOf(
  image: string | URL | Blob | BufferSource,
  signal: AbortSignal,
): Promise<Picture> {
  const unread = (why: unknown) =>
    failure("read", `the image of the environment cannot be read: ${why}`);
  if (typeof image === "string" || image instanceof URL) {
    const res = await fetch(image, { signal }).catch((e: unknown) => {
      throw unread(e);
    });
    if (!res.ok) throw unread(`${image}: ${res.status}`);
    const body = await res.blob().catch((e: unknown) => {
      throw unread(e);
    });
    return pictureOf(body, signal);
  }
  if (image instanceof Blob) {
    const bytes = await image.arrayBuffer().catch((e: unknown) => {
      throw unread(e);
    });
    return readHdr(new Uint8Array(bytes));
  }
  const bytes = ArrayBuffer.isView(image)
    ? new Uint8Array(image.buffer, image.byteOffset, image.byteLength)
    : new Uint8Array(image);
  return readHdr(bytes);
}

const MOST_SIDE = 16384;
const MOST_PIXELS = 8192 * 4096;

export function readHdr(file: Uint8Array): Picture {
  let at = 0;
  const cut = () => failure("truncated", "the .hdr file is cut off");
  const need = (bytes: number) => {
    if (at + bytes > file.length) throw cut();
  };
  const line = () => {
    const end = file.indexOf(10, at);
    if (end < 0) throw cut();
    const text = String.fromCharCode(...file.subarray(at, Math.min(end, at + 80)));
    at = end + 1;
    return text.trimEnd();
  };
  const not = (why: string) => failure("format", `not a .hdr file that miru3d reads: ${why}`);
  if (!line().startsWith("#?")) throw not("it does not start with #?");
  for (let text = line(); text; text = line()) {
    if (text.startsWith("FORMAT=") && text !== "FORMAT=32-bit_rle_rgbe") throw not(text);
  }
  const size = /^-Y (\d+) \+X (\d+)$/.exec(line());
  const [width, height] = [Number(size?.[2]), Number(size?.[1])];
  if (!(width > 0 && height > 0)) throw not("no line `-Y height +X width`");
  if (width > MOST_SIDE || height > MOST_SIDE || width * height > MOST_PIXELS) {
    throw failure("too-large", `the .hdr file is ${width} × ${height}`);
  }
  const rgbe = new Uint8Array(width * height * 4);
  const broken = () => failure("broken", "the .hdr file has a row that does not fit");
  for (let y = 0; y < height; y++) {
    const row = y * width * 4;
    const packed =
      width >= 8 &&
      width < 32768 &&
      file[at] === 2 &&
      file[at + 1] === 2 &&
      (file[at + 2] ?? 0) < 128;
    if (!packed) {
      need(width * 4);
      rgbe.set(file.subarray(at, at + width * 4), row);
      at += width * 4;
      continue;
    }
    need(4);
    if ((((file[at + 2] ?? 0) << 8) | (file[at + 3] ?? 0)) !== width) throw broken();
    at += 4;
    for (let part = 0; part < 4; part++) {
      for (let x = 0; x < width; ) {
        need(1);
        let count = file[at++] ?? 0;
        const same = count > 128;
        if (same) count -= 128;
        if (!count || x + count > width) throw broken();
        need(same ? 1 : count);
        for (const end = x + count; x < end; x++) {
          rgbe[row + x * 4 + part] = file[same ? at : at++] ?? 0;
        }
        if (same) at++;
      }
    }
  }
  return { width, height, rgbe };
}
