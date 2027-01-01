// Writes Gaussian splats in every format that miru3d opens, for the scripts that make models.
//
// A splat is { place, turn, size, color, opacity, shine }. The turn is x, y, z, w, the size is that of
// one sigma, the color is sRGB, and `shine` has the colors of the spherical harmonics after the flat
// one: 0, 3, 8 or 15 of them. Y is up.
import { gzipSync, zstdCompressSync } from "node:zlib";
import { Model } from "./gltf.mjs";

const FLAT = 0.28209479177387814;
const HALF = Math.SQRT1_2;

/** Which spherical harmonics change their sign when Y and Z do */
const TURNED = [-1, -1, 1, -1, 1, 1, -1, 1, -1, 1, -1, -1, 1, -1, 1];
/** The same splat with Y down and Z away, as PLY and SPLAT have it */
export function turned({ place: [x, y, z], turn: [a, b, c, d], shine, ...more }) {
  return {
    ...more,
    place: [x, -y, -z],
    turn: [d, -c, b, -a],
    shine: shine.map((color, i) => color.map((v) => v * TURNED[i])),
  };
}

const flat = (c) => (c - 0.5) / FLAT;
const byte = (v) => Math.min(255, Math.max(0, Math.round(v)));
/** The largest of four numbers, and the others for a largest one above 0 */
function smallest(turn) {
  const most = turn.reduce((k, v, i) => (Math.abs(v) > Math.abs(turn[k]) ? i : k), 0);
  const length = Math.hypot(...turn) * Math.sign(turn[most]);
  return [most, turn.filter((_, i) => i !== most).map((v) => v / length)];
}
/** The spherical harmonics as `f_rest_*` has them: all of red first */
const rest = ({ shine }) => [0, 1, 2].flatMap((c) => shine.map((color) => color[c]));

function header(elements) {
  const lines = elements.flatMap(({ name, count, type, names }) => [
    `element ${name} ${count}`,
    ...names.map((n) => `property ${type} ${n}`),
  ]);
  return Buffer.from(
    `ply\nformat binary_little_endian 1.0\n${lines.join("\n")}\nend_header\n`,
    "latin1",
  );
}

/** As the program that came with the paper writes it */
export function ply(splats) {
  const all = splats.map(turned);
  const names = [
    ...["x", "y", "z", "nx", "ny", "nz", "f_dc_0", "f_dc_1", "f_dc_2"],
    ...rest(all[0]).map((_, i) => `f_rest_${i}`),
    ...["opacity", "scale_0", "scale_1", "scale_2", "rot_0", "rot_1", "rot_2", "rot_3"],
  ];
  const rows = all.flatMap((s) => {
    const opacity = Math.min(0.99999, s.opacity);
    return [
      ...[...s.place, 0, 0, 0, ...s.color.map(flat), ...rest(s)],
      ...[Math.log(opacity / (1 - opacity)), ...s.size.map(Math.log)],
      ...[s.turn[3], ...s.turn.slice(0, 3)],
    ];
  });
  const head = header([{ name: "vertex", count: all.length, type: "float", names }]);
  return Buffer.concat([head, Buffer.from(new Float32Array(rows).buffer)]);
}

/** The smaller one of PlayCanvas */
export function packedPly(splats) {
  const all = splats.map(turned);
  const chunks = [];
  const vertices = [];
  const axes = ["x", "y", "z"];
  const pack = (v, low, high) => {
    const part = (i, steps) => {
      const size = high[i] - low[i];
      return size > 0 ? Math.round(((v[i] - low[i]) / size) * steps) : 0;
    };
    return ((part(0, 2047) << 21) | (part(1, 1023) << 11) | part(2, 2047)) >>> 0;
  };
  for (let i = 0; i < all.length; i += 256) {
    const group = all.slice(i, i + 256);
    const ends = (get) =>
      [Math.min, Math.max].map((end) => [0, 1, 2].map((k) => end(...group.map((s) => get(s)[k]))));
    const places = ends((s) => s.place);
    const sizes = ends((s) => s.size.map(Math.log));
    const colors = ends((s) => s.color);
    chunks.push(...[places, sizes, colors].flat(2));
    for (const s of group) {
      const [most, others] = smallest([s.turn[3], ...s.turn.slice(0, 3)]);
      const [a, b, c] = others.map((v) => Math.round((v * HALF + 0.5) * 1023));
      const color = s.color.map((v, k) => {
        const size = colors[1][k] - colors[0][k];
        return size > 0 ? byte(((v - colors[0][k]) / size) * 255) : 0;
      });
      const bytes = [...color, byte(s.opacity * 255)];
      vertices.push(
        pack(s.place, ...places),
        ((most << 30) | (a << 20) | (b << 10) | c) >>> 0,
        pack(s.size.map(Math.log), ...sizes),
        Buffer.from(bytes).readUInt32BE(),
      );
    }
  }
  const range = (name, of = axes) =>
    ["min", "max"].flatMap((end) => of.map((axis) => `${end}_${name}${axis}`));
  const shine = all.map(rest);
  const elements = [
    {
      ...{ name: "chunk", count: chunks.length / 18, type: "float" },
      names: [...range(""), ...range("scale_"), ...range("", ["r", "g", "b"])],
    },
    {
      ...{ name: "vertex", count: all.length, type: "uint" },
      names: ["position", "rotation", "scale", "color"].map((n) => `packed_${n}`),
    },
    ...(shine[0].length
      ? [
          {
            ...{ name: "sh", count: all.length, type: "uchar" },
            names: shine[0].map((_, i) => `f_rest_${i}`),
          },
        ]
      : []),
  ];
  return Buffer.concat([
    header(elements),
    Buffer.from(new Float32Array(chunks).buffer),
    Buffer.from(new Uint32Array(vertices).buffer),
    Buffer.from(shine.flat().map((v) => byte(((v + 4) * 255) / 8))),
  ]);
}

/** Without the spherical harmonics, which the format does not have */
export function splat(splats) {
  return Buffer.concat(
    splats.map(turned).map((s) => {
      const length = Math.hypot(...s.turn);
      const [x, y, z, w] = s.turn.map((v) => byte((v / length) * 128 + 128));
      return Buffer.concat([
        Buffer.from(new Float32Array([...s.place, ...s.size]).buffer),
        Buffer.from([...s.color.map((v) => byte(v * 255)), byte(s.opacity * 255), w, x, y, z]),
      ]);
    }),
  );
}

/** Version 2 and 3 are packed with gzip, and 4 with zstd. */
export function spz(splats, version = 3) {
  const FRACTION = 12;
  const degree = [0, 3, 8, 15].indexOf(splats[0].shine.length);
  const lists = [
    splats.flatMap((s) =>
      s.place.flatMap((v) => {
        const whole = Math.round(v * 2 ** FRACTION);
        return [whole & 255, (whole >> 8) & 255, (whole >> 16) & 255];
      }),
    ),
    splats.map((s) => byte(s.opacity * 255)),
    splats.flatMap((s) => s.color.map((v) => byte((flat(v) * 0.15 + 0.5) * 255))),
    splats.flatMap((s) => s.size.map((v) => byte((Math.log(v) + 10) * 16))),
    splats.flatMap(({ turn }) => {
      if (version === 2) {
        const length = Math.hypot(...turn) * (turn[3] < 0 ? -1 : 1);
        return turn.slice(0, 3).map((v) => byte((v / length) * 127.5 + 127.5));
      }
      const [most, others] = smallest(turn);
      const bits = others.reduce(
        (bits, v) => (bits << 10) | (v < 0 ? 512 : 0) | Math.round((Math.abs(v) / HALF) * 511),
        most,
      );
      return [...Buffer.from(new Int32Array([bits]).buffer)];
    }),
    splats.flatMap((s) => s.shine.flat().map((v) => byte(v * 128 + 128))),
  ].map((list) => Buffer.from(list));
  const used = lists.filter((l) => l.length);
  const words = (...v) => Buffer.from(new Uint32Array(v).buffer);
  const start = Buffer.concat([
    words(0x5053474e, version, splats.length),
    Buffer.from([degree, FRACTION, 0, version === 4 ? used.length : 0]),
  ]);
  if (version < 4) return gzipSync(Buffer.concat([start, ...lists]));
  const packed = used.map((l) => zstdCompressSync(l));
  const table = used.flatMap((l, i) => [packed[i].length, 0, l.length, 0]);
  return Buffer.concat([start, words(32, 0, 0, 0), words(...table), ...packed]);
}

/**
 * With `KHR_gaussian_splatting`. The splats after the first `split` are in a node that is turned,
 * moved and larger, but they are still where they belong.
 */
export function glb(splats, split = splats.length) {
  const model = new Model();
  const [move, scale] = [[0.5, -1, 0.25], 2];
  const inside = (s) => {
    const own = turned({ ...s, place: s.place.map((v, i) => (v - move[i]) / scale) });
    return { ...own, size: s.size.map((v) => v / scale) };
  };
  const primitive = (all, bytes) => {
    const numbers = (get, type) => model.numbers(new Float32Array(all.flatMap(get)), type);
    const own = (name) => `KHR_gaussian_splatting:${name}`;
    const place = all.map((s) => s.place.map(Math.fround));
    const end = (of) => [0, 1, 2].map((k) => of(...place.map((p) => p[k])));
    const attributes = {
      POSITION: model.numbers(new Float32Array(place.flat()), "VEC3", {
        min: end(Math.min),
        max: end(Math.max),
      }),
      [own("ROTATION")]: numbers((s) => s.turn, "VEC4"),
      [own("SCALE")]: numbers((s) => s.size, "VEC3"),
      [own("OPACITY")]: bytes
        ? model.numbers(new Uint8Array(all.map((s) => byte(s.opacity * 255))), "SCALAR", {
            normalized: true,
          })
        : numbers((s) => [s.opacity], "SCALAR"),
      [own("SH_DEGREE_0_COEF_0")]: numbers((s) => s.color.map(flat), "VEC3"),
    };
    all[0].shine.forEach((_, i) => {
      const degree = i < 3 ? 1 : i < 8 ? 2 : 3;
      const first = [0, 0, 3, 8][degree];
      const name = own(`SH_DEGREE_${degree}_COEF_${i - first}`);
      attributes[name] = numbers((s) => s.shine[i], "VEC3");
    });
    const e = {
      ...{ kernel: "ellipse", colorSpace: "srgb_rec709_display" },
      ...{ projection: "perspective", sortingMethod: "cameraDistance" },
    };
    return { mode: 0, attributes, extensions: { KHR_gaussian_splatting: e } };
  };
  const [first, second] = [splats.slice(0, split), splats.slice(split).map(inside)];
  const meshes = [{ primitives: [primitive(first, true)] }];
  if (second.length) meshes.push({ primitives: [primitive(second, false)] });
  return model.glb({
    extensionsUsed: ["KHR_gaussian_splatting"],
    scenes: [{ nodes: meshes.map((_, i) => i) }],
    nodes: [
      { name: "first", mesh: 0 },
      {
        ...{ name: "second", mesh: 1, translation: move },
        ...{ rotation: [1, 0, 0, 0], scale: [scale, scale, scale] },
      },
    ].slice(0, meshes.length),
    meshes,
  });
}
