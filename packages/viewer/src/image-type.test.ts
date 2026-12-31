import { expect, test } from "vitest";
import { pixelsOfOther } from "./image-size.ts";
import { imageType, pixelsOf } from "./image-type.ts";

const u32 = (n: number) => [n >>> 24, (n >>> 16) & 255, (n >>> 8) & 255, n & 255];
const text = (s: string) => [...s].map((c) => c.charCodeAt(0));
const PNG = [0x89, ...text("PNG"), 13, 10, 26, 10];
const ihdr = (w: number, h: number) => [...u32(13), ...text("IHDR"), ...u32(w), ...u32(h)];
const pixels = (bytes: number[]) => {
  const b = Uint8Array.from(bytes);
  const type = imageType(b);
  return pixelsOf(b, type) || pixelsOfOther(b, type);
};

test("reads the size of a PNG, also behind Apple's chunk", () => {
  expect(pixels([...PNG, ...ihdr(30000, 20000)])).toBe(600_000_000);
  const cgbi = [...u32(4), ...text("CgBI"), 0, 0, 0, 0, ...u32(0)];
  expect(pixels([...PNG, ...cgbi, ...ihdr(30000, 20000)])).toBe(600_000_000);
});

test("reads the size of a GIF and of a JPEG behind other segments", () => {
  expect(pixels([...text("GIF89a"), 0x30, 0x75, 0x20, 0x4e])).toBe(600_000_000);
  const app0 = [0xff, 0xe0, 0, 4, 1, 2];
  const tables = [0xff, 0xc4, 0, 3, 9];
  const frame = [0xff, 0xc2, 0, 11, 8, 0x4e, 0x20, 0x75, 0x30];
  expect(pixels([0xff, 0xd8, ...app0, ...tables, ...frame])).toBe(600_000_000);
  expect(pixels([0xff, 0xd8, 0xff, ...app0, 0xff, 0x01, 0xff, 0xff, ...frame])).toBe(600_000_000);
});

test("a file that is cut short or says nothing has no size", () => {
  expect(pixels([...PNG, ...u32(13), ...text("IH")])).toBe(0);
  expect(pixels([...PNG, ...u32(7), ...text("IHDR"), ...u32(30000), ...u32(30000)])).toBe(0);
  expect(pixels([0xff, 0xd8, 0xff, 0xe0, 0, 0])).toBe(0);
  expect(pixels([0xff, 0xd8, 0xff])).toBe(0);
  expect(pixels(text("GIF8"))).toBe(0);
  expect(pixels(text("RIFF....WEBP"))).toBe(0);
  expect(pixels(text("BM"))).toBe(0);
  expect(pixels([...u32(0), ...text("ftypavif")])).toBe(Number.POSITIVE_INFINITY);
  // A box that is shorter than its own head does not go on forever.
  for (const size of [1, 3]) {
    const short = [...box("ftyp", text("avif")), ...u32(size), ...text("meta")];
    expect(pixels(short)).toBe(Number.POSITIVE_INFINITY);
  }
});

const little = (n: number, bytes: number) =>
  Array.from({ length: bytes }, (_, i) => Math.floor(n / 256 ** i) & 255);
const box = (name: string, ...parts: number[][]): number[] => {
  const data = parts.flat();
  return [...u32(8 + data.length), ...text(name), ...data];
};

test("reads the size of the three kinds of WebP", () => {
  const webp = (kind: string, data: number[]) =>
    pixels([...text(`RIFF....WEBP${kind}`), ...little(data.length, 4), ...data]);
  const large = [...little(29999, 3), ...little(19999, 3)];
  expect(webp("VP8X", [0, 0, 0, 0, ...large])).toBe(600_000_000);
  expect(webp("VP8L", [0x2f, ...little(16383 + 9999 * 2 ** 14, 4)])).toBe(163_840_000);
  const frame = [0, 0, 0, 0x9d, 1, 0x2a, ...little(16383, 2), ...little(10000, 2)];
  expect(webp("VP8 ", frame)).toBe(163_830_000);
});

test("reads the size of a BMP, in the old way too and from the top", () => {
  const bmp = (...head: number[]) => pixels([...text("BM"), ...Array(12).fill(0), ...head]);
  expect(bmp(...little(40, 4), ...little(30000, 4), ...little(20000, 4))).toBe(600_000_000);
  expect(bmp(...little(40, 4), ...little(30000, 4), ...little(2 ** 32 - 20000, 4))).toBe(
    600_000_000,
  );
  expect(bmp(...little(12, 4), ...little(30000, 2), ...little(20000, 2))).toBe(600_000_000);
});

test("reads the size of an AVIF: of the image and not of its tiles, and of a moving one", () => {
  const ispe = (w: number, h: number) => box("ispe", u32(0), u32(w), u32(h));
  const meta = (...sizes: number[][]) =>
    box("meta", u32(0), box("hdlr", u32(0)), box("iprp", box("ipco", ...sizes)));
  const still = [...box("ftyp", text("avif")), ...meta(ispe(512, 512), ispe(30000, 20000))];
  expect(pixels(still)).toBe(600_000_000);
  // It says only in the list of what it goes with that it is an AVIF.
  const other = box("ftyp", text("mif1"), u32(0), text("miafavif"));
  expect(pixels([...other, ...box("mdat", ispe(9, 9)), ...meta(ispe(30000, 20000))])).toBe(
    600_000_000,
  );
  const head = box("tkhd", Array(76).fill(0), [0x75, 0x30, 0, 0], [0x4e, 0x20, 0, 0]);
  // A box can have its length in 8 bytes, after its name.
  const inner = ispe(30000, 20000);
  const long = [...u32(1), ...text("ipco"), ...u32(0), ...u32(16 + inner.length), ...inner];
  const wide = [...box("ftyp", text("avif")), ...box("meta", u32(0), box("iprp", long))];
  expect(pixels(wide)).toBe(600_000_000);
  // One that does not say it is not opened.
  expect(pixels(box("ftyp", text("avif")))).toBe(Number.POSITIVE_INFINITY);
  const moving = [...box("ftyp", text("avis")), ...box("moov", box("trak", head))];
  expect(imageType(Uint8Array.from(moving))).toBe("avif");
  expect(pixels(moving)).toBe(600_000_000);
});
