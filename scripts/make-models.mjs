// Makes the models for trying miru3d by hand, in .artifacts/models:  node scripts/make-models.mjs
//   knot.glb      a bumpy knot with a texture
//   large.glb     the same knot with a million triangles, about 30 MB
//   crate/        crate.obj, crate.mtl and textures/crate.png
//   splats.*      the knot on a floor as 60,000 Gaussian splats, in every format for them
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { png } from "./gltf.mjs";
import * as splats from "./splats.mjs";

const out = join(import.meta.dirname, "../.artifacts/models");
mkdirSync(join(out, "crate/textures"), { recursive: true });
const save = (name, data) => {
  writeFileSync(join(out, name), data);
  console.log(name, data.length, "bytes");
};

const TAU = Math.PI * 2;
const sub = (a, b) => a.map((x, i) => x - b[i]);
const cross = (a, b) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const unit = (a) => a.map((x) => x / Math.hypot(...a));

function knot(u, v) {
  const at = (t) => {
    const r = 1 + 0.42 * Math.cos(3 * t);
    return [r * Math.cos(2 * t), 0.42 * Math.sin(3 * t), r * Math.sin(2 * t)];
  };
  const center = at(u * TAU);
  const along = unit(sub(at(u * TAU + 1e-3), center));
  const side = unit(cross(along, [0, 1, 0]));
  const up = cross(side, along);
  const r = 0.21 + 0.012 * Math.sin(u * TAU * 90) * Math.sin(v * TAU * 8);
  const [c, s] = [Math.cos(v * TAU) * r, Math.sin(v * TAU) * r];
  return center.map((x, i) => x + side[i] * c + up[i] * s);
}

/** The surface f(u, v) as nu x nv squares, in a GLB. */
function surface(nu, nv, f, image) {
  const count = (nu + 1) * (nv + 1);
  const pos = new Float32Array(count * 3);
  const nor = new Float32Array(count * 3);
  const uv = new Float32Array(count * 2);
  const idx = new Uint32Array(nu * nv * 6);
  const [min, max] = [Array(3).fill(Infinity), Array(3).fill(-Infinity)];
  const e = 1e-4;
  for (let j = 0, k = 0; j <= nv; j++) {
    for (let i = 0; i <= nu; i++, k++) {
      const [u, v] = [i / nu, j / nv];
      const p = f(u, v);
      const n = cross(sub(f(u + e, v), f(u - e, v)), sub(f(u, v + e), f(u, v - e)));
      pos.set(p, k * 3);
      nor.set(unit(n), k * 3);
      uv.set([u * 8, v], k * 2);
      p.forEach((x, a) => {
        min[a] = Math.min(min[a], Math.fround(x));
        max[a] = Math.max(max[a], Math.fround(x));
      });
    }
  }
  for (let j = 0, q = 0; j < nv; j++) {
    for (let i = 0; i < nu; i++, q += 6) {
      const a = j * (nu + 1) + i;
      const c = a + nu + 1;
      idx.set([a, a + 1, c + 1, a, c + 1, c], q);
    }
  }
  const views = [pos, nor, uv, idx].map((a) => Buffer.from(a.buffer));
  if (image) views.push(Buffer.concat([image, Buffer.alloc(-image.length & 3)]));
  let size = 0;
  const bufferViews = views.map((v) => {
    const view = { buffer: 0, byteOffset: size, byteLength: v.length };
    size += v.length;
    return view;
  });
  const accessor = (bufferView, componentType, count, type, more) => ({
    ...{ bufferView, componentType, count, type },
    ...more,
  });
  const pbr = image
    ? { baseColorTexture: { index: 0 }, metallicFactor: 0, roughnessFactor: 0.6 }
    : { baseColorFactor: [0.35, 0.5, 0.8, 1], metallicFactor: 0, roughnessFactor: 0.45 };
  const attributes = { POSITION: 0, NORMAL: 1, TEXCOORD_0: 2 };
  const json = {
    asset: { version: "2.0", generator: "miru3d make-models" },
    scene: 0,
    scenes: [{ nodes: [0] }],
    nodes: [{ mesh: 0 }],
    meshes: [{ primitives: [{ attributes, indices: 3, material: 0 }] }],
    materials: [{ pbrMetallicRoughness: pbr }],
    accessors: [
      accessor(0, 5126, count, "VEC3", { min, max }),
      accessor(1, 5126, count, "VEC3"),
      accessor(2, 5126, count, "VEC2"),
      accessor(3, 5125, idx.length, "SCALAR"),
    ],
    bufferViews,
    buffers: [{ byteLength: size }],
    ...(image && {
      images: [{ bufferView: 4, mimeType: "image/png" }],
      textures: [{ source: 0 }],
    }),
  };
  let text = Buffer.from(JSON.stringify(json));
  text = Buffer.concat([text, Buffer.alloc(-text.length & 3, " ")]);
  const words = (...v) => Buffer.from(new Uint32Array(v).buffer);
  return Buffer.concat([
    words(0x46546c67, 2, 28 + text.length + size, text.length, 0x4e4f534a),
    text,
    words(size, 0x004e4942),
    ...views,
  ]);
}

const stripes = png(256, (u, v) => {
  const w = 0.5 + 0.5 * Math.sin((u + v) * TAU * 4);
  return [0.85 * w + 0.1, 0.35 + 0.2 * w, 0.3 + 0.3 * (1 - w)];
});
save("knot.glb", surface(400, 40, knot, stripes));
save("large.glb", surface(2100, 255, knot));

// A crate, one unit wide. The image has an arrow that points up, to see that it is not flipped.
const plank = png(256, (u, v) => {
  const [x, y] = [Math.abs(u - 0.5), v];
  if ((y > 0.2 && y < 0.5 && x < (y - 0.2) * 0.8) || (y >= 0.5 && y < 0.8 && x < 0.08)) {
    return [0.95, 0.95, 0.9];
  }
  const edge = u < 0.08 || u > 0.92 || v < 0.08 || v > 0.92;
  const gap = Math.abs(((v * 5) % 1) - 0.5) > 0.47;
  const k = (edge ? 0.6 : 0.85) * (gap ? 0.6 : 1);
  return [0.8 * k, 0.55 * k, 0.3 * k];
});
const corner = (i) => [i & 1, (i >> 1) & 1, i >> 2].map((x) => x - 0.5).join(" ");
const sides = [
  [5, 6, 8, 7],
  [2, 1, 3, 4],
  [6, 2, 4, 8],
  [1, 5, 7, 3],
  [7, 8, 4, 3],
  [1, 2, 6, 5],
];
const obj = [
  "mtllib crate.mtl",
  "o crate",
  ...Array.from({ length: 8 }, (_, i) => `v ${corner(i)}`),
  ...["vt 0 0", "vt 1 0", "vt 1 1", "vt 0 1"],
  "usemtl wood",
  ...sides.map((s) => `f ${s.map((v, i) => `${v}/${i + 1}`).join(" ")}`),
];
save("crate/crate.obj", `${obj.join("\n")}\n`);
save("crate/crate.mtl", "newmtl wood\nKd 0.8 0.8 0.8\nNs 40\nmap_Kd textures/crate.png\n");
save("crate/textures/crate.png", plank);

// The knot again, as a program that makes splats from photos would have it: flat ones on the
// surface, whose shine is in their spherical harmonics.
const LIGHT = unit([3, 5, 4]);
const dot = (a, b) => a.reduce((sum, v, i) => sum + v * b[i], 0);
/** From the directions of the three axes to x, y, z, w */
function turnOf([a, b, c]) {
  const half = (v) => Math.sqrt(Math.max(0, 1 + v)) / 2;
  return [
    half(a[0] - b[1] - c[2]) * (b[2] < c[1] ? -1 : 1),
    half(b[1] - a[0] - c[2]) * (c[0] < a[2] ? -1 : 1),
    half(c[2] - a[0] - b[1]) * (a[1] < b[0] ? -1 : 1),
    half(a[0] + b[1] + c[2]),
  ];
}
/** The light that comes back in the direction of a mirror, as spherical harmonics */
function shineOf(normal) {
  const [x, y, z] = LIGHT.map((v, i) => v - 2 * dot(LIGHT, normal) * normal[i]);
  const five = 5 * z * z - 1;
  const strength = dot(LIGHT, normal) > 0 ? 0.8 : 0;
  const waves = [
    [0.5, [-0.4886 * y, 0.4886 * z, -0.4886 * x]],
    [0.4, [1.0925 * x * y, -1.0925 * y * z, 0.3154 * (3 * z * z - 1)]],
    [0.4, [-1.0925 * x * z, 0.5463 * (x * x - y * y)]],
    [0.3, [-0.59 * y * (3 * x * x - y * y), 2.8906 * x * y * z, -0.457 * y * five]],
    [0.3, [0.3732 * z * (5 * z * z - 3), -0.457 * x * five]],
    [0.3, [1.4453 * z * (x * x - y * y), -0.59 * x * (x * x - 3 * y * y)]],
  ];
  return waves.flatMap(([part, all]) => all.map((v) => Array(3).fill(v * part * strength)));
}
/** The same numbers in every run */
let seed = 1;
const random = () => {
  seed = (seed * 48271) % 2147483647;
  return seed / 2147483647;
};
const capture = [];
for (let i = 0; i < 50_000; i++) {
  const [u, v] = [random(), random()];
  const along = unit(sub(knot(u + 1e-4, v), knot(u - 1e-4, v)));
  const normal = unit(cross(along, sub(knot(u, v + 1e-4), knot(u, v - 1e-4))));
  const stripe = 0.5 + 0.5 * Math.sin((u * 8 + v) * TAU * 4);
  const light = 0.45 + 0.55 * Math.max(0, dot(normal, LIGHT));
  const color = [0.85 * stripe + 0.1, 0.35 + 0.2 * stripe, 0.3 + 0.3 * (1 - stripe)];
  capture.push({
    place: knot(u, v),
    turn: turnOf([along, cross(normal, along), normal]),
    size: [0.022 + 0.01 * random(), 0.012, 0.002],
    color: color.map((c) => c * light),
    opacity: 0.6 + 0.4 * random(),
    shine: shineOf(normal),
  });
}
for (let i = 0; i < 10_000; i++) {
  const [r, a] = [Math.sqrt(random()) * 2.2, random() * TAU];
  const [x, z] = [r * Math.cos(a), r * Math.sin(a)];
  const grey = (Math.floor(x * 2) + Math.floor(z * 2)) % 2 ? 0.75 : 0.5;
  capture.push({
    place: [x, -0.75, z],
    turn: [Math.SQRT1_2, 0, 0, Math.SQRT1_2],
    ...{ size: [0.03, 0.03, 0.001], color: [grey, grey, grey * 1.05], opacity: 0.9 },
    shine: Array(15).fill([0, 0, 0]),
  });
}
save("splats.ply", splats.ply(capture));
save("splats-packed.ply", splats.packedPly(capture));
save("splats.splat", splats.splat(capture));
save("splats.spz", splats.spz(capture));
save("splats-4.spz", splats.spz(capture, 4));
save("splats.glb", splats.glb(capture, 50_000));
