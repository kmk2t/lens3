// Makes the model on the first screen of the demo page, demo/src/dinos.glb:  node scripts/make-dinos.mjs
// Three dinosaurs of soft rubber that hop, and wobble when they land. Their shapes are formulas: balls
// and capsules that melt into each other. From them come the surface, an image with the face and the
// belly, darker folds as colors of the points, and two morph targets, which the animation moves.
// The file is in the repo, so this only has to run after a change here.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { Model, png } from "./gltf.mjs";

/** Seconds until all of them are as they were at the start */
const LOOP = 7;
const FRAMES = 30;
/** Size of the cells that the surface is made from */
const CELL = 0.036;
const IMAGE = 1024;
/** Steps of the whole numbers that positions are written in */
const STEPS = 16000;

// The shapes. +Z is where they look, +Y is up, and the left half is the mirror of the right one.
// `k` is how far a part melts into the others. Those with `accent` have the third color.

const ball = (p, r, k = 0.12, accent = false) => ({ p, r, k, accent });
const limb = (a, b, ra, rb, k = 0.1, accent = false) => ({ a, b, ra, rb, k, accent });

const DINOS = [
  {
    ...{ name: "rex", height: 1.16, at: [0.6, 0.3], yaw: 0.02, hops: [0.5, 1.45] },
    colors: { main: "#ffd231", belly: "#fff8dd", accent: "#ff7d4d" },
    parts: [
      ball([0, 0.4, -0.05], [0.31, 0.35, 0.3]),
      ball([0, 0.93, 0.08], [0.39, 0.33, 0.37], 0.16),
      ball([0, 0.84, 0.4], [0.3, 0.21, 0.24], 0.14),
      limb([0, 0.3, -0.24], [0, 0.17, -0.7], 0.22, 0.1, 0.16),
      limb([0.19, 0.26, 0.02], [0.22, 0.1, 0.13], 0.17, 0.145, 0.07),
      limb([0.27, 0.56, 0.17], [0.34, 0.49, 0.32], 0.078, 0.07, 0.045),
      ball([0, 1.26, -0.02], [0.075, 0.07, 0.1], 0.035, true),
      ball([0, 1.16, -0.24], [0.075, 0.08, 0.1], 0.035, true),
      ball([0, 0.74, -0.33], [0.075, 0.09, 0.1], 0.035, true),
      ball([0, 0.5, -0.42], [0.07, 0.085, 0.1], 0.035, true),
    ],
    belly: { at: [0, 0.36, 0.3], r: [0.24, 0.31, 0.26] },
    eye: { at: [0.3, 1.02, 0.36], r: 0.092 },
    cheek: { at: [0.36, 0.84, 0.36], r: 0.085 },
    mouth: [
      [0, 0.745, 0.66],
      [0.07, 0.75, 0.64],
      [0.14, 0.77, 0.6],
      [0.2, 0.8, 0.54],
    ],
    nose: { at: [0.075, 0.93, 0.62], r: 0.018 },
  },
  {
    ...{ name: "tri", height: 0.95, at: [-0.66, 0.22], yaw: 0.42, hops: [3.1] },
    colors: { main: "#ff5f6d", belly: "#ffe6c7", accent: "#ffd23f" },
    parts: [
      ball([0, 0.4, -0.22], [0.37, 0.33, 0.42]),
      ball([0, 0.5, 0.32], [0.32, 0.29, 0.29], 0.11),
      ball([0, 0.4, 0.57], [0.2, 0.17, 0.17], 0.1),
      ball([0, 0.72, 0.13], [0.5, 0.43, 0.12], 0.07),
      limb([0.23, 0.25, 0.1], [0.25, 0.1, 0.13], 0.155, 0.135, 0.06),
      limb([0.25, 0.25, -0.46], [0.27, 0.1, -0.46], 0.165, 0.14, 0.06),
      limb([0, 0.36, -0.58], [0, 0.28, -0.84], 0.16, 0.085, 0.12),
      limb([0.18, 0.72, 0.42], [0.25, 0.95, 0.6], 0.09, 0.058, 0.035, true),
      limb([0, 0.53, 0.66], [0, 0.68, 0.78], 0.078, 0.055, 0.035, true),
      ball([0, 1.16, 0.12], [0.085, 0.085, 0.085], 0.03, true),
      ball([0.25, 1.09, 0.12], [0.085, 0.085, 0.085], 0.03, true),
      ball([0.44, 0.9, 0.12], [0.085, 0.085, 0.085], 0.03, true),
      ball([0.51, 0.66, 0.12], [0.085, 0.085, 0.085], 0.03, true),
    ],
    belly: { at: [0, 0.14, -0.16], r: [0.28, 0.2, 0.42] },
    eye: { at: [0.25, 0.56, 0.56], r: 0.08 },
    cheek: { at: [0.28, 0.41, 0.55], r: 0.075 },
    mouth: [
      [0, 0.3, 0.72],
      [0.05, 0.305, 0.71],
      [0.1, 0.32, 0.68],
      [0.14, 0.34, 0.64],
    ],
    nose: { at: [0.06, 0.44, 0.74], r: 0.016 },
  },
  {
    ...{ name: "bronto", height: 1.34, at: [-0.02, -0.55], yaw: 0.3, hops: [5] },
    colors: { main: "#22c7b5", belly: "#dafff3", accent: "#ffd05c" },
    parts: [
      ball([0, 0.42, -0.16], [0.38, 0.34, 0.44]),
      limb([0, 0.56, 0.14], [0, 1.02, 0.34], 0.225, 0.175, 0.16),
      ball([0, 1.17, 0.42], [0.28, 0.24, 0.3], 0.1),
      limb([0, 0.4, -0.52], [0, 0.22, -0.96], 0.2, 0.1, 0.16),
      limb([0.22, 0.26, 0.12], [0.24, 0.1, 0.15], 0.165, 0.14, 0.06),
      limb([0.23, 0.26, -0.42], [0.25, 0.1, -0.42], 0.17, 0.14, 0.06),
      ball([0, 1.41, 0.34], [0.065, 0.07, 0.085], 0.03, true),
      ball([0, 0.8, 0], [0.075, 0.08, 0.1], 0.035, true),
      ball([0, 0.79, -0.24], [0.075, 0.085, 0.11], 0.035, true),
      ball([0, 0.68, -0.48], [0.07, 0.08, 0.1], 0.035, true),
    ],
    belly: { at: [0, 0.16, 0.02], r: [0.27, 0.3, 0.46] },
    eye: { at: [0.24, 1.22, 0.6], r: 0.08 },
    cheek: { at: [0.26, 1.07, 0.58], r: 0.072 },
    mouth: [
      [0, 1.03, 0.69],
      [0.055, 1.035, 0.68],
      [0.11, 1.05, 0.65],
      [0.155, 1.07, 0.6],
    ],
    nose: { at: [0.055, 1.19, 0.72], r: 0.016 },
  },
];

const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const smooth = (a, b, v) => {
  const t = clamp((v - a) / (b - a));
  return t * t * (3 - 2 * t);
};
const add = (a, b, s = 1) => a.map((v, i) => v + b[i] * s);
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
const unit = (v) => v.map((x) => x / (Math.hypot(...v) || 1));
const mix = (a, b, t) => a.map((v, i) => v + (b[i] - v) * t);

// Distances: below 0 inside of the shape

function toBall(x, y, z, { p, r }) {
  const [dx, dy, dz] = [x - p[0], y - p[1], z - p[2]];
  const a = Math.hypot(dx / r[0], dy / r[1], dz / r[2]);
  const b = Math.hypot(dx / r[0] ** 2, dy / r[1] ** 2, dz / r[2] ** 2);
  return b < 1e-6 ? -Math.min(...r) : (a * (a - 1)) / b;
}
function toLimb(x, y, z, { a, b, ra, rb }) {
  const [bx, by, bz] = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
  const [ax, ay, az] = [x - a[0], y - a[1], z - a[2]];
  const h = clamp((ax * bx + ay * by + az * bz) / (bx * bx + by * by + bz * bz));
  return Math.hypot(ax - bx * h, ay - by * h, az - bz * h) - (ra + (rb - ra) * h);
}
function melt(a, b, k) {
  const h = Math.max(k - Math.abs(a - b), 0) / k;
  return Math.min(a, b) - (h * h * k) / 4;
}
/** The distance to the shape, and how much nearer the third color is than the first */
function field(dino, [px, y, z]) {
  const x = Math.abs(px);
  let [all, main, accent] = [9, 9, 9];
  for (const part of dino.parts) {
    const d = part.p ? toBall(x, y, z, part) : toLimb(x, y, z, part);
    all = melt(all, d, part.k);
    if (part.accent) accent = Math.min(accent, d);
    else main = melt(main, d, part.k);
  }
  return [all, accent - main];
}
const distance = (dino, p) => field(dino, p)[0];
function normalAt(dino, p) {
  const h = 0.004;
  const along = (i) => {
    const step = [0, 0, 0];
    step[i] = h;
    return distance(dino, add(p, step)) - distance(dino, add(p, step, -1));
  };
  return unit([along(0), along(1), along(2)]);
}
/** The nearest point on the surface */
function onSurface(dino, p, times = 14) {
  let q = p;
  for (let i = 0; i < times; i++) q = add(q, normalAt(dino, q), -distance(dino, q) * 0.9);
  return q;
}

/** The surface as triangles, with one point in each cell that it goes through (surface nets) */
function surface(dino) {
  const low = [-1.1, -0.06, -1.3];
  const n = [1.1, 1.62, 1.1].map((v, i) => Math.ceil((v - low[i]) / CELL) + 1);
  // The same on both sides of the middle
  low[0] = (-(n[0] - 1) * CELL) / 2;
  const at = (i, j, k) => i + n[0] * (j + n[1] * k);
  const grid = new Float32Array(n[0] * n[1] * n[2]);
  const each = (from, to, f) => {
    for (let k = from; k < n[2] - to; k++)
      for (let j = from; j < n[1] - to; j++) for (let i = from; i < n[0] - to; i++) f(i, j, k);
  };
  each(0, 0, (i, j, k) => {
    grid[at(i, j, k)] = distance(
      dino,
      [i, j, k].map((c, a) => low[a] + c * CELL),
    );
  });
  const ids = new Int32Array(grid.length).fill(-1);
  const points = [];
  each(0, 1, (i, j, k) => {
    const corner = (q) => grid[at(i + (q & 1), j + ((q >> 1) & 1), k + (q >> 2))];
    let sum = [0, 0, 0];
    let count = 0;
    for (let a = 0; a < 8; a++)
      for (let axis = 0; axis < 3; axis++) {
        const b = a | (1 << axis);
        const [from, to] = [corner(a), corner(b)];
        if (a === b || from < 0 === to < 0) continue;
        const place = [a & 1, (a >> 1) & 1, a >> 2];
        place[axis] = from / (from - to);
        sum = add(sum, place);
        count++;
      }
    if (!count) return;
    ids[at(i, j, k)] = points.length;
    const p = [i, j, k].map((c, a) => low[a] + (c + sum[a] / count) * CELL);
    points.push(onSurface(dino, p, 3));
  });
  const faces = [];
  each(1, 1, (i, j, k) => {
    const inside = grid[at(i, j, k)] < 0;
    const quad = (next, ...around) => {
      if (inside === grid[next] < 0) return;
      const [a, b, c, d] = around.map((cell) => ids[cell]);
      faces.push(...(inside ? [[a, b, c], [a, c, d]] : [[a, c, b], [a, d, c]])); // biome-ignore format: two triangles
    };
    quad(at(i + 1, j, k), at(i, j - 1, k - 1), at(i, j, k - 1), at(i, j, k), at(i, j - 1, k));
    quad(at(i, j + 1, k), at(i - 1, j, k - 1), at(i - 1, j, k), at(i, j, k), at(i, j, k - 1));
    quad(at(i, j, k + 1), at(i - 1, j - 1, k), at(i, j - 1, k), at(i, j, k), at(i - 1, j, k));
  });
  return { points, faces };
}

// The image. The surface is cut into pieces that look about the same way, each is laid flat as seen
// from there, and every pixel gets the color of its place on the surface.

const FLAT = [
  [2, 1],
  [0, 2],
  [0, 1],
];
/** The whole numbers that are inside of a flat triangle */
function covered([a, b, c]) {
  const area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
  const cells = [];
  const [x0, x1] = [Math.min(a[0], b[0], c[0]), Math.max(a[0], b[0], c[0])].map(Math.round);
  const [y0, y1] = [Math.min(a[1], b[1], c[1]), Math.max(a[1], b[1], c[1])].map(Math.round);
  for (let y = y0; y <= y1; y++)
    for (let x = x0; x <= x1; x++) {
      const s = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / area;
      const t = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / area;
      if (Math.min(s, t, 1 - s - t) > 0.02) cells.push(`${x},${y}`);
    }
  return cells;
}
function unfold({ points, faces }, normals) {
  // Which of the six sides each triangle looks to, a little as its neighbors do
  const edges = new Map();
  faces.forEach((f, t) => {
    for (let e = 0; e < 3; e++) {
      const key = [f[e], f[(e + 1) % 3]].sort((a, b) => a - b).join();
      edges.set(key, [...(edges.get(key) ?? []), t]);
    }
  });
  const beside = faces.map(() => []);
  for (const [a, b] of edges.values()) {
    if (b === undefined) continue;
    beside[a].push(b);
    beside[b].push(a);
  }
  const facing = faces.map((f) => unit(f.reduce((sum, i) => add(sum, normals[i]), [0, 0, 0])));
  const score = (t, side) => facing[t][side >> 1] * (side & 1 ? -1 : 1);
  let sides = faces.map((_, t) =>
    [0, 1, 2, 3, 4, 5].reduce((best, s) => (score(t, s) > score(t, best) ? s : best), 0),
  );
  for (let round = 0; round < 12; round++)
    sides = sides.map((own, t) => {
      const other = beside[t].map((b) => sides[b]).find((s, i, all) => all.indexOf(s) !== i);
      return other !== undefined && score(t, other) > 0.35 ? other : own;
    });

  const pieces = [];
  const seen = new Set();
  faces.forEach((_, first) => {
    if (seen.has(first)) return;
    const piece = { side: sides[first], faces: [first] };
    const [u, v] = FLAT[piece.side >> 1];
    // A horn in front of a nose looks the same way as the nose: what is taken goes to another piece.
    const taken = new Set();
    const fits = (t) => {
      const cells = covered(faces[t].map((i) => [points[i][u] * 400, points[i][v] * 400]));
      if (cells.some((c) => taken.has(c))) return false;
      for (const c of cells) taken.add(c);
      return true;
    };
    fits(first);
    seen.add(first);
    for (const t of piece.faces)
      for (const b of beside[t])
        if (!seen.has(b) && sides[b] === piece.side && fits(b)) {
          seen.add(b);
          piece.faces.push(b);
        }
    const corners = piece.faces.flatMap((t) => faces[t].map((i) => points[i]));
    piece.low = [u, v].map((a) => corners.reduce((m, p) => Math.min(m, p[a]), 9));
    piece.size = [u, v].map(
      (a, i) => corners.reduce((m, p) => Math.max(m, p[a]), -9) - piece.low[i],
    );
    pieces.push(piece);
  });

  // In rows, the highest first, as large as they fit
  pieces.sort((a, b) => b.size[1] - a.size[1]);
  const gap = 6;
  const place = (scale) => {
    let [x, y, row] = [gap, gap, 0];
    for (const piece of pieces) {
      const [w, h] = piece.size.map((s) => Math.ceil(s * scale) + gap);
      if (x + w > IMAGE) [x, y, row] = [gap, y + row, 0];
      piece.at = [x, y];
      x += w;
      row = Math.max(row, h);
    }
    return y + row <= IMAGE;
  };
  let scale = 900;
  while (!place(scale)) scale *= 0.99;

  // A point has a place in every piece that it is a corner of.
  const corners = [];
  const laid = [];
  for (const { side, faces: own, low, at } of pieces) {
    const [u, v] = FLAT[side >> 1];
    const ids = new Map();
    for (const t of own)
      laid.push(
        faces[t].map((i) => {
          if (!ids.has(i)) {
            ids.set(i, corners.length);
            const p = points[i];
            corners.push({
              i,
              px: at[0] + (p[u] - low[0]) * scale,
              py: at[1] + (p[v] - low[1]) * scale,
            });
          }
          return ids.get(i);
        }),
      );
  }
  return { corners, faces: laid, scale };
}

function paint({ corners, faces, scale }, points, color) {
  const pixels = new Array(IMAGE * IMAGE);
  for (const face of faces) {
    const [a, b, c] = face.map((i) => corners[i]);
    const area = (b.px - a.px) * (c.py - a.py) - (c.px - a.px) * (b.py - a.py);
    if (Math.abs(area) < 1e-9) continue;
    const range = (key) => [
      Math.floor(Math.min(a[key], b[key], c[key])) - 1,
      Math.ceil(Math.max(a[key], b[key], c[key])) + 1,
    ];
    const [[x0, x1], [y0, y1]] = [range("px"), range("py")];
    for (let y = y0; y <= y1; y++)
      for (let x = x0; x <= x1; x++) {
        const [dx, dy] = [x + 0.5 - a.px, y + 0.5 - a.py];
        const s = (dx * (c.py - a.py) - (c.px - a.px) * dy) / area;
        const t = ((b.px - a.px) * dy - dx * (b.py - a.py)) / area;
        const inside = s >= 0 && t >= 0 && s + t <= 1;
        // Some pixels around the piece get a color too, as an image is read a little over its edge.
        if (
          !inside &&
          (Math.min(s, t, 1 - s - t) * Math.sqrt(Math.abs(area)) < -2.5 || pixels[y * IMAGE + x])
        )
          continue;
        const [p, q, r] = [a, b, c].map((corner) => points[corner.i]);
        const parts = [1 - s - t, s, t].map((v) => Math.max(v, 0));
        const sum = parts[0] + parts[1] + parts[2];
        const place = [0, 1, 2].map(
          (i) => (p[i] * parts[0] + q[i] * parts[1] + r[i] * parts[2]) / sum,
        );
        pixels[y * IMAGE + x] = color(place, 1 / scale);
      }
  }
  return pixels;
}

const linear = (hex) =>
  [1, 3, 5].map((i) => {
    const v = Number.parseInt(hex.slice(i, i + 2), 16) / 255;
    return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  });
const encode = (v) => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);
const INK = [0.07, 0.035, 0.06];

/** The color of a place on the surface. `soft` is the size of a pixel. */
function painter(dino) {
  const [main, belly, accent] = ["main", "belly", "accent"].map((c) => linear(dino.colors[c]));
  const eye = onSurface(dino, dino.eye.at);
  const out = normalAt(dino, eye);
  const up = unit(add([0, 1, 0], out, -out[1]));
  const right = cross(up, out);
  const cheek = onSurface(dino, dino.cheek.at);
  const nose = onSurface(dino, dino.nose.at);
  const mouth = dino.mouth.map((p) => onSurface(dino, p));
  const toLine = (p) =>
    Math.min(
      ...mouth.slice(1).map((b, i) => toLimb(...p, { a: mouth[i], b, ra: 0, rb: 0 })), // from each to the next
    );
  return (place, soft) => {
    const p = [Math.abs(place[0]), place[1], place[2]];
    /** 1 inside of an edge, and 0 outside. `d` is in the size of the model. */
    const within = (d) => 1 - smooth(-soft, soft, d);
    let c = main;
    const inBelly = Math.hypot(...p.map((v, i) => (v - dino.belly.at[i]) / dino.belly.r[i]));
    c = mix(c, belly, within((inBelly - 1) * 0.28));
    c = mix(c, accent, within(field(dino, p)[1] / 2));
    const toCheek = Math.hypot(...add(p, cheek, -1)) / dino.cheek.r;
    c = mix(c, [1, 0.25, 0.3], 0.75 * (1 - smooth(0.4, 1.05, toCheek)));
    c = mix(c, INK, within(toLine(p) - 0.0135));
    c = mix(c, INK, 0.85 * within(Math.hypot(...add(p, nose, -1)) - dino.nose.r));

    // A large dark eye with two lights in it, which are on the same side in both eyes
    const d = add(p, eye, -1);
    if (Math.abs(dot(d, out)) > dino.eye.r * 1.6) return c;
    const [x, y] = [dot(d, right) / dino.eye.r, dot(d, up) / dino.eye.r];
    const inEye = within((Math.hypot(x / 0.84, y) - 1) * dino.eye.r);
    const side = place[0] < 0 ? -1 : 1;
    const light = (lx, ly, r) => within((Math.hypot(x * side - lx, y - ly) - r) * dino.eye.r);
    const lights = Math.max(light(-0.3, 0.34, 0.3), 0.8 * light(0.3, -0.3, 0.14));
    return mix(mix(c, INK, inEye), [1, 1, 1], lights * inEye);
  };
}

/** The color of a fold: where the surface is near in all directions, less light comes in. */
function foldAt(dino, p, n) {
  let near = 0;
  for (let i = 1; i <= 5; i++) {
    const d = 0.045 * i;
    near += ((d - distance(dino, add(p, n, d))) / d) * 0.5 ** i;
  }
  return mix([1, 1, 1], [0.5, 0.36, 0.5], clamp(near * 1.7) * 0.5);
}

// What moves. Both targets are for a weight of 1, and the animation goes from about -0.4 to 1.

/** Pressed down from above: it gets lower and wider, most of all near the floor. */
const squash = ([x, y, z], height) => {
  const wide = 1 + 0.34 * Math.exp(-((y / (0.55 * height)) ** 2));
  return [x * wide, y - 0.3 * height * (1 - Math.exp(-y / (0.45 * height))), z * wide];
};
/** The feet stay, and the head goes forward. */
const nod = ([x, y, z], height) => {
  const k = (y / height) ** 2;
  return [x, y - 0.03 * height * k, z + 0.2 * height * k];
};
/** The normal of a surface that is moved by `move` */
function turned(move, p, n, height) {
  const h = 1e-3;
  const [x, y, z] = [0, 1, 2].map((a) => {
    const step = [0, 0, 0];
    step[a] = h;
    return add(move(add(p, step), height), move(p, height), -1);
  });
  return unit(
    add(
      add(
        cross(y, z).map((v) => v * n[0]),
        cross(z, x),
        n[1],
      ),
      cross(x, y),
      n[2],
    ),
  );
}

/** Height, squash and nod in every frame. Springs do the wobble, as in rubber. */
function motion(hops) {
  const [CROUCH, AIR, UP] = [0.24, 0.52, 0.34];
  const step = 1 / 600;
  const frames = [];
  let [s, sv, b, bv] = [0, 0, 0, 0];
  // Twice, so that the start already has what is left of the end
  for (let i = 0; i <= 2 * LOOP * 600; i++) {
    const time = (i * step) % LOOP;
    const since = Math.min(...hops.map((h) => (time - h + LOOP) % LOOP));
    const flight = (since - CROUCH) / AIR;
    const flies = flight > 0 && flight < 1;
    if (since < step) bv += 2.2;
    if (Math.abs(flight) < step / AIR / 2) sv -= 7;
    if (Math.abs(flight - 1) < step / AIR / 2) [sv, bv] = [sv + 15, bv + 4.5];
    const press = since < CROUCH ? 0.55 : flies ? -0.12 : 0;
    sv += (-((Math.PI * 2 * 3.1) ** 2) * (s - press) - 2 * 0.2 * (Math.PI * 2 * 3.1) * sv) * step;
    bv += (-((Math.PI * 2 * 2.3) ** 2) * b - 2 * 0.17 * (Math.PI * 2 * 2.3) * bv) * step;
    s += sv * step;
    b += bv * step;
    if (i >= LOOP * 600 && (i - LOOP * 600) % (600 / FRAMES) === 0) {
      const breath = 0.05 * Math.sin((time / LOOP) * Math.PI * 2 * 4 + hops[0]);
      frames.push({
        up: flies ? 4 * UP * flight * (1 - flight) : 0,
        weights: [clamp(s + breath, -0.45, 1.05), clamp(b, -0.6, 0.8)],
      });
    }
  }
  return frames;
}

const m = new Model();
const [nodes, meshes, materials, images, textures, channels, samplers] = [
  [],
  [],
  [],
  [],
  [],
  [],
  [],
];
const roots = [];
const times = m.numbers(
  new Float32Array(Array.from({ length: LOOP * FRAMES + 1 }, (_, i) => i / FRAMES)),
  "SCALAR",
  { min: [0], max: [LOOP] },
);
const range = (list) =>
  Object.fromEntries(
    Object.entries({ min: Math.min, max: Math.max }).map(([name, f]) => [
      name,
      [0, 1, 2].map((a) => list.reduce((v, p) => f(v, p[a]), list[0][a])),
    ]),
  );
/** Three numbers in the space of four, as glTF wants it. `steps` is what 1 becomes. */
function packed(Type, list, steps, more) {
  const numbers = list.map((v) => v.map((x) => Math.round(x * steps)));
  const data = new Type(numbers.flatMap((v) => [...v, 0]));
  const stride = Type.BYTES_PER_ELEMENT * 4;
  const view = m.view({ ...m.bytes(data), byteStride: stride, target: 34962 });
  const limits = more?.normalized ? {} : range(numbers);
  const id = m.accessor(view, data, "VEC4", { ...limits, ...more });
  m.accessors[id].type = "VEC3";
  return id;
}

for (const dino of DINOS) {
  const shape = surface(dino);
  const low = shape.points.reduce((v, p) => Math.min(v, p[1]), 9);
  const high = shape.points.reduce((v, p) => Math.max(v, p[1]), -9);
  const size = dino.height / (high - low);
  const normals = shape.points.map((p) => normalAt(dino, p));
  const flat = unfold(shape, normals);
  const pixels = paint(flat, shape.points, painter(dino));
  const main = linear(dino.colors.main);
  const image = png(IMAGE, (u, v) => (pixels[v * IMAGE * IMAGE + u * IMAGE] ?? main).map(encode));

  const placed = shape.points.map(([x, y, z]) => [x * size, (y - low) * size, z * size]);
  const of = (list) => flat.corners.map(({ i }) => list[i]);
  const target = (move) => ({
    POSITION: packed(Int16Array, of(placed.map((p) => add(move(p, dino.height), p, -1))), STEPS),
    NORMAL: packed(
      Int8Array,
      of(
        placed.map((p, i) =>
          add(turned(move, p, normals[i], dino.height), normals[i], -1).map((v) => clamp(v, -1, 1)),
        ),
      ),
      127,
      { normalized: true },
    ),
  });
  const folds = shape.points.map((p, i) => foldAt(dino, p, normals[i]));
  const colors = new Uint8Array(
    of(folds).flatMap((c) => [...c.map((v) => Math.round(v * 255)), 255]),
  );
  const uvs = new Uint16Array(
    flat.corners.flatMap(({ px, py }) => [px, py].map((v) => Math.round((v / IMAGE) * 65535))),
  );
  const mesh =
    meshes.push({
      name: dino.name,
      weights: [0, 0],
      extras: { targetNames: ["squash", "nod"] },
      primitives: [
        {
          attributes: {
            POSITION: packed(Int16Array, of(placed), STEPS),
            NORMAL: packed(Int8Array, of(normals), 127, { normalized: true }),
            TEXCOORD_0: m.numbers(uvs, "VEC2", { normalized: true }),
            COLOR_0: m.numbers(colors, "VEC4", { normalized: true }),
          },
          targets: [target(squash), target(nod)],
          indices: m.numbers(new Uint16Array(flat.faces.flat()), "SCALAR"),
          material: materials.length,
        },
      ],
    }) - 1;
  materials.push({
    name: `${dino.name} rubber`,
    pbrMetallicRoughness: {
      baseColorTexture: { index: textures.length },
      metallicFactor: 0,
      roughnessFactor: 0.5,
    },
    extensions: {
      KHR_materials_clearcoat: { clearcoatFactor: 0.35, clearcoatRoughnessFactor: 0.32 },
    },
  });
  textures.push({ source: images.length });
  images.push({ mimeType: "image/png", bufferView: m.view(m.bytes(image)) });

  // The mesh is in whole numbers, so a node brings it back to meters.
  const body = nodes.push({ name: dino.name, mesh, scale: [1, 1, 1].map((v) => v / STEPS) }) - 1;
  const [x, z] = dino.at;
  const rotation = [0, Math.sin(dino.yaw / 2), 0, Math.cos(dino.yaw / 2)];
  const root =
    nodes.push({ name: `${dino.name} place`, children: [body], translation: [x, 0, z], rotation }) -
    1;
  roots.push(root);
  const frames = motion(dino.hops);
  const channel = (node, path, values, type) => {
    const output = m.numbers(new Float32Array(values), type);
    channels.push({
      sampler: samplers.push({ input: times, output, interpolation: "LINEAR" }) - 1,
      target: { node, path },
    });
  };
  channel(root, "translation", frames.flatMap(({ up }) => [x, up, z]), "VEC3"); // biome-ignore format: short
  channel(body, "weights", frames.flatMap(({ weights }) => weights), "SCALAR"); // biome-ignore format: short
  console.log(dino.name, flat.faces.length, "triangles,", flat.corners.length, "points,", flat.scale.toFixed(0), "pixels for 1,", image.length, "bytes of image"); // biome-ignore format: a log
}

const glb = m.glb({
  extensionsUsed: ["KHR_materials_clearcoat", "KHR_mesh_quantization"],
  extensionsRequired: ["KHR_mesh_quantization"],
  scenes: [{ nodes: roots }],
  nodes,
  meshes,
  materials,
  textures,
  images,
  animations: [{ name: "hops", samplers, channels }],
});
writeFileSync(join(import.meta.dirname, "../demo/src/dinos.glb"), glb);
console.log("demo/src/dinos.glb", glb.length, "bytes");
