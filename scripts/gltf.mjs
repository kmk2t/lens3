// Small helpers to write PNG and glTF files, for the scripts that make models.
import { crc32, deflateSync } from "node:zlib";

/** A square image. `pixel(u, v)` gives [r, g, b] from 0 to 1. */
export function png(size, pixel) {
  const row = size * 3 + 1;
  const raw = Buffer.alloc(size * row);
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const rgb = pixel(x / size, y / size).map((v) => Math.round(v * 255));
      raw.set(rgb, y * row + 1 + x * 3);
    }
  }
  const chunk = (type, data) => {
    const b = Buffer.alloc(12 + data.length);
    b.writeUInt32BE(data.length, 0);
    b.write(type, 4, "latin1");
    data.copy(b, 8);
    b.writeUInt32BE(crc32(b.subarray(4, 8 + data.length)), 8 + data.length);
    return b;
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(size, 0);
  head.writeUInt32BE(size, 4);
  head.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([
    Buffer.from("\x89PNG\r\n\x1a\n", "latin1"),
    chunk("IHDR", head),
    chunk("IDAT", deflateSync(raw)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

const TYPES = new Map([
  [Int8Array, 5120],
  [Uint8Array, 5121],
  [Int16Array, 5122],
  [Uint16Array, 5123],
  [Uint32Array, 5125],
  [Float32Array, 5126],
]);
const PARTS = { SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT4: 16 };

/** Collects the binary data of a model, and writes it as .glb or as .gltf. */
export class Model {
  views = [];
  accessors = [];
  #parts = [];
  #size = 0;

  /** Adds bytes and gives the place of them: { buffer, byteOffset, byteLength }. */
  bytes(data) {
    const part = Buffer.from(data.buffer, data.byteOffset, data.byteLength);
    const place = { buffer: 0, byteOffset: this.#size, byteLength: part.length };
    const pad = -part.length & 3;
    this.#parts.push(part, Buffer.alloc(pad));
    this.#size += part.length + pad;
    return place;
  }
  view(view) {
    return this.views.push(view) - 1;
  }
  /** Numbers as an accessor. `more` is added to it. */
  numbers(data, type, more) {
    return this.accessor(this.view(this.bytes(data)), data, type, more);
  }
  accessor(bufferView, data, type, more) {
    const componentType = TYPES.get(data.constructor);
    const count = data.length / PARTS[type];
    return this.accessors.push({ bufferView, componentType, count, type, ...more }) - 1;
  }

  #json(json, buffer) {
    return {
      asset: { version: "2.0", generator: "miru3d scripts" },
      scene: 0,
      ...json,
      accessors: this.accessors,
      bufferViews: this.views,
      buffers: [{ ...buffer, byteLength: this.#size }, ...(json.buffers ?? [])],
    };
  }
  get data() {
    return Buffer.concat(this.#parts);
  }
  glb(json) {
    let text = Buffer.from(JSON.stringify(this.#json(json)));
    text = Buffer.concat([text, Buffer.alloc(-text.length & 3, " ")]);
    const words = (...v) => Buffer.from(new Uint32Array(v).buffer);
    return Buffer.concat([
      words(0x46546c67, 2, 28 + text.length + this.#size, text.length, 0x4e4f534a),
      text,
      words(this.#size, 0x004e4942),
      ...this.#parts,
    ]);
  }
  gltf(json, uri) {
    return `${JSON.stringify(this.#json(json, { uri }), null, 1)}\n`;
  }
}
