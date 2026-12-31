import { describe, expect, it } from "vitest";
import { ViewerError } from "./files.ts";
import { readHdr } from "./hdr.ts";

const text = (s: string) => [...s].map((c) => c.charCodeAt(0));
const header = (size: string, format = "32-bit_rle_rgbe") =>
  text(`#?RADIANCE\n# made by a test\nFORMAT=${format}\n\n${size}\n`);

const WIDTH = 16;
const rows = [0, 1, 2].map((y) =>
  Array.from({ length: WIDTH }, (_, x) =>
    y === 1 ? [x * 16, 255 - x, x * x, 129] : [200, x < 9 ? 10 : 20, y, 128],
  ),
);
const flat = () => new Uint8Array([...header("-Y 3 +X 16"), ...rows.flat(2)]);

function packed() {
  const body = rows.flatMap((row) => {
    const out = [2, 2, 0, WIDTH];
    for (let part = 0; part < 4; part++) {
      const values = row.map((pixel) => pixel[part] ?? 0);
      for (let x = 0; x < values.length; ) {
        let end = x + 1;
        while (values[end] === values[x]) end++;
        if (end - x > 2) out.push(128 + end - x, values[x] ?? 0);
        else out.push(end - x, ...values.slice(x, end));
        x = end;
      }
    }
    return out;
  });
  return new Uint8Array([...header("-Y 3 +X 16"), ...body]);
}

const code = (file: Uint8Array) => {
  try {
    readHdr(file);
  } catch (e) {
    return ViewerError.from(e).code;
  }
  return "read";
};

describe("readHdr", () => {
  it("reads the same from a file with and without compression", () => {
    const expected = { width: WIDTH, height: 3, rgbe: new Uint8Array(rows.flat(2)) };
    expect(readHdr(flat())).toEqual(expected);
    expect(packed().length).toBeLessThan(flat().length);
    expect(readHdr(packed())).toEqual(expected);
  });

  it("reads rows that are too short to be compressed", () => {
    const file = new Uint8Array([...header("-Y 1 +X 2"), 2, 2, 3, 128, 4, 5, 6, 129]);
    expect([...readHdr(file).rgbe]).toEqual([2, 2, 3, 128, 4, 5, 6, 129]);
  });

  it("has a reason for a file that is cut off anywhere", () => {
    for (const file of [flat(), packed()]) {
      for (let end = 0; end < file.length; end++) {
        expect(code(file.subarray(0, end)), `${end} bytes`).toMatch(/^(truncated|format)$/);
      }
    }
  });

  it("has a reason for what is not such a file", () => {
    expect(code(new Uint8Array(text("\x89PNG\r\n\x1a\n")))).toBe("format");
    expect(code(new Uint8Array(header("+X 16 -Y 3")))).toBe("format");
    expect(code(new Uint8Array(header("")))).toBe("format");
    expect(code(new Uint8Array(header("-Y 0 +X 16")))).toBe("format");
    expect(code(new Uint8Array(header("-Y 3 +X 16", "32-bit_rle_xyze")))).toBe("format");
  });

  it("refuses a picture that is too large before it takes the memory", () => {
    expect(code(new Uint8Array(header("-Y 1 +X 16385")))).toBe("too-large");
    expect(code(new Uint8Array(header("-Y 16385 +X 1")))).toBe("too-large");
    expect(code(new Uint8Array(header("-Y 4097 +X 8192")))).toBe("too-large");
  });

  it("has a reason for runs that do not fit into their row", () => {
    const start = [...header("-Y 1 +X 16"), 2, 2, 0, 16];
    expect(code(new Uint8Array([...start, 128 + 17, 1]))).toBe("broken");
    expect(code(new Uint8Array([...start, 0]))).toBe("broken");
  });
});
