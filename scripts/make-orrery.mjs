// Makes one of the models of the demo page, demo/src/orrery.glb:  node scripts/make-orrery.mjs
// A small machine of brass that turns four planets around a lamp of glass. Each part shows something of
// the viewer: worn metal, thin glass with a tint, a clear coat, images, and an animation without a seam.
// It is in the repo, so this only has to run after a change here.
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { Model, png } from "./gltf.mjs";

const TAU = Math.PI * 2;
/** Seconds until every planet is where it was */
const LOOP = 24;

const m = new Model();
const meshes = [];
const nodes = [];
const channels = [];
const samplers = [];

const unit = (v) => v.map((x) => x / (Math.hypot(...v) || 1));

/** How often the image of the wear fits into a meter */
const WEAR = 22;
const GEAR_THICKNESS = 0.0042;
const WHEELS = [
  { teeth: 20, r: 0.0215, height: 0.1555 },
  { teeth: 26, r: 0.0275, height: 0.1365 },
  { teeth: 32, r: 0.0335, height: 0.1175 },
  { teeth: 38, r: 0.0395, height: 0.0985 },
];
const PLATE = { r: 0.0755, top: 0.0345 };
/** What keeps the light away from the parts around the axis. It is round, so it does so while it turns. */
const DISCS = [
  ...WHEELS.map(({ r, height }) => ({ r, levels: [height, height + GEAR_THICKNESS] })),
  { r: PLATE.r, levels: [PLATE.top] },
];
/** Directions to all sides, evenly */
const AROUND = Array.from({ length: 96 }, (_, i) => {
  const [y, a] = [((i + 0.5) / 96) * 2 - 1, i * Math.PI * (3 - Math.sqrt(5))];
  const r = Math.sqrt(1 - y * y);
  return [r * Math.cos(a), y, r * Math.sin(a)];
});
/** How much of the light gets to a point between the discs. Some always does, so it is from 0.16 to 1. */
function lightAt([x, y, z], normal) {
  let [open, all] = [0, 0];
  for (const [dx, dy, dz] of AROUND) {
    const facing = dx * normal[0] + dy * normal[1] + dz * normal[2];
    if (facing <= 0) continue;
    all += facing;
    const hidden = DISCS.some(({ r, levels }) =>
      levels.some((level) => {
        const far = (level - y) / dy;
        return far > 0.0006 && Math.hypot(x + dx * far, z + dz * far) < r;
      }),
    );
    if (!hidden) open += facing;
  }
  return 0.16 + (0.84 * open) / all;
}

/**
 * A shape from points with their normals, and faces that count from 0. A part around the axis says at
 * which height it is, and is darker where the discs keep the light away.
 */
function shape(points, normals, faces, uvs, height) {
  const [min, max] = [Math.min, Math.max].map((f) =>
    [0, 1, 2].map((a) =>
      points.reduce((m, p) => f(m, Math.fround(p[a])), Math.fround(points[0][a])),
    ),
  );
  const indices = points.length > 65535 ? Uint32Array : Uint16Array;
  const colors = () =>
    points.flatMap(([x, y, z], i) => {
      const gray = Math.round(lightAt([x, y + height, z], normals[i]) * 255);
      return [gray, gray, gray, 255];
    });
  return {
    attributes: {
      POSITION: m.numbers(new Float32Array(points.flat()), "VEC3", { min, max }),
      NORMAL: m.numbers(new Float32Array(normals.flat()), "VEC3"),
      TEXCOORD_0: m.numbers(new Float32Array(uvs.flat()), "VEC2"),
      ...(height !== undefined && {
        COLOR_0: m.numbers(new Uint8Array(colors()), "VEC4", { normalized: true }),
      }),
    },
    indices: m.numbers(new indices(faces), "SCALAR"),
  };
}

/**
 * Turns outlines around the Y axis. Each one is a list of [radius, height] from the bottom to the top
 * of the outside, and is smooth in itself. Between two of them is an edge. `repeat` is how often
 * the image of the material goes around. Without it, the image is that of the wear, in its size.
 */
function lathe(outlines, across = 72, { repeat, height } = {}) {
  const [points, normals, faces, uvs] = [[], [], [], []];
  for (const line of outlines) {
    const first = points.length;
    const widest = Math.max(...line.map(([r]) => r));
    const times = repeat ?? Math.max(Math.round(widest * TAU * WEAR), 1);
    let along = 0;
    line.forEach(([r, y], j) => {
      if (j > 0) along += Math.hypot(r - line[j - 1][0], y - line[j - 1][1]);
      const v = repeat ? 1 - j / (line.length - 1) : along * WEAR;
      const [a, b] = [line[Math.max(j - 1, 0)], line[Math.min(j + 1, line.length - 1)]];
      const [nr, ny] = unit([b[1] - a[1], a[0] - b[0]]);
      for (let i = 0; i <= across; i++) {
        const [s, c] = [Math.sin((i / across) * TAU), Math.cos((i / across) * TAU)];
        points.push([r * s, y, r * c]);
        normals.push([nr * s, ny, nr * c]);
        uvs.push([(i / across) * times, v]);
        if (i === across || j === line.length - 1) continue;
        const k = first + j * (across + 1) + i;
        faces.push(k, k + 1, k + across + 2, k, k + across + 2, k + across + 1);
      }
    });
  }
  return shape(points, normals, faces, uvs, height);
}

/** A part of a circle as an outline, from one angle to another. 0 is to the outside, a quarter is up. */
const arc = (r, y, radius, from, to, steps = 8) =>
  Array.from({ length: steps + 1 }, (_, i) => {
    const a = from + ((to - from) * i) / steps;
    return [Math.max(r + radius * Math.cos(a), 0), y + radius * Math.sin(a)];
  });
const QUARTER = TAU / 4;
const disc = (r, y, height, edge = height / 4) => [
  [
    [0, y],
    [r - edge, y],
  ],
  [
    ...arc(r - edge, y + edge, edge, -QUARTER, 0, 5),
    ...arc(r - edge, y + height - edge, edge, 0, QUARTER, 5),
  ],
  [
    [r - edge, y + height],
    [0, y + height],
  ],
];
const ball = (r, across, steps) =>
  lathe([arc(0, 0, r, -QUARTER, QUARTER, steps)], across, { repeat: 1 });
const torus = (r, thick, across = 96) => lathe([arc(r, 0, thick, -TAU / 2, TAU / 2, 10)], across);
const rod = (r, from, to) =>
  lathe(
    [
      [
        [r, from],
        [r, to],
      ],
    ],
    16,
  );

function gear({ teeth, r, height }) {
  const [depth, hole, rings] = [0.0042, 0.006, 6];
  const bevel = 0.00035;
  const [points, normals, faces, uvs] = [[], [], [], []];
  const outline = (inside) =>
    Array.from({ length: teeth * 4 }, (_, i) => {
      const [k, side] = [i % 4, i % 4 < 2 ? 1 : -1];
      const a =
        ((Math.floor(i / 4) + [0.06, 0.2, 0.44, 0.58][k]) / teeth) * TAU + (side * inside) / r;
      const at = (k === 1 || k === 2 ? r : r - depth) - inside;
      return [Math.sin(a) * at, Math.cos(a) * at];
    });
  const [rim, face] = [outline(0), outline(bevel)];
  const count = rim.length;
  const wearOffset = [teeth * 0.37, teeth * 0.23];
  const put = ([x, y, z], normal) => {
    uvs.push([x * WEAR + wearOffset[0], (z + y) * WEAR + wearOffset[1]]);
    normals.push(normal);
    return points.push([x, y, z]) - 1;
  };
  for (const [y, up] of [
    [GEAR_THICKNESS, 1],
    [0, -1],
  ]) {
    const first = points.length;
    const root = r - depth - bevel;
    for (let k = 0; k <= rings; k++)
      for (const [x, z] of face) {
        const to = k === 0 ? 1 : (root + ((hole - root) * k) / rings) / Math.hypot(x, z);
        put([x * to, y, z * to], [0, up, 0]);
      }
    for (let i = 0; i < rings * count; i++) {
      const [a, b] = [first + i, first + i - (i % count) + ((i + 1) % count)];
      const quad = [a, b, b + count, a, b + count, a + count];
      faces.push(...(up > 0 ? quad : quad.reverse()));
    }
  }
  rim.forEach((a, i) => {
    const j = (i + 1) % count;
    const b = rim[j];
    const out = unit([a[1] - b[1], 0, b[0] - a[0]]);
    const band = ([from, low], [to, high], up) => {
      const corners = [
        [from[i], low],
        [from[j], low],
        [to[j], high],
        [to[i], high],
      ];
      const k = corners.map(([[x, z], y]) => put([x, y, z], unit([out[0], up, out[2]])));
      faces.push(k[0], k[1], k[2], k[0], k[2], k[3]);
    };
    band([face, 0], [rim, bevel], -1);
    band([rim, bevel], [rim, GEAR_THICKNESS - bevel], 0);
    band([rim, GEAR_THICKNESS - bevel], [face, GEAR_THICKNESS], 1);
  });
  return shape(points, normals, faces, uvs, height);
}

const materials = [];
const textures = [];
const images = [];
function image(pixel, size = 256) {
  const bufferView = m.view(m.bytes(png(size, pixel)));
  images.push({ bufferView, mimeType: "image/png" });
  return { index: textures.push({ source: images.length - 1 }) - 1 };
}
const material = (name, pbrMetallicRoughness, extensions) =>
  materials.push({ name, pbrMetallicRoughness, ...(extensions && { extensions }) }) - 1;
const metal = (name, color, roughnessFactor) =>
  material(name, { baseColorFactor: [...color, 1], metallicFactor: 1, roughnessFactor });
const coated = (name, pbr) =>
  material(
    name,
    { metallicFactor: 0, roughnessFactor: 0.55, ...pbr },
    { KHR_materials_clearcoat: { clearcoatFactor: 1, clearcoatRoughnessFactor: 0.03 } },
  );
// Without a thickness it is an empty ball of thin glass, and what is inside is seen as it is.
const clear = (name, color) =>
  material(
    name,
    { baseColorFactor: [...color, 1], metallicFactor: 0, roughnessFactor: 0.02 },
    {
      KHR_materials_transmission: { transmissionFactor: 1 },
      KHR_materials_ior: { ior: 1.5 },
    },
  );

/** Bands of clouds, bent a little. Every wave fits around the planet, so there is no seam. */
function clouds(u, v) {
  const bend =
    0.012 * Math.sin(u * TAU * 3 + v * 21) +
    0.008 * Math.sin(u * TAU * 7 - v * 34) +
    0.004 * Math.sin(u * TAU * 13 + v * 55);
  const y = v + bend * Math.sin(v * Math.PI);
  const band = 0.5 + 0.32 * Math.sin(y * 31) + 0.18 * Math.sin(y * 67 + 1.3);
  const [light, dark] = [
    [0.96, 0.87, 0.71],
    [0.76, 0.43, 0.24],
  ];
  return light.map((c, i) => c + (dark[i] - c) * band);
}
/** Ten degrees of the dial: a line for every two, and a longer one at the start */
function dial(u, v) {
  const near = (every, width) => Math.abs(((u * every + 0.5) % 1) - 0.5) / every < width;
  const long = v > 0.12 && v < 0.88 && near(1, 0.05);
  return long || (v > 0.12 && v < 0.5 && near(5, 0.028)) ? [0.16, 0.12, 0.08] : [0.93, 0.78, 0.5];
}

let seed = 1;
/** The same numbers from 0 to 1 each time the script runs */
const random = () => {
  seed = (seed * 48271) % 2147483647;
  return seed / 2147483647;
};
/** Soft spots of chance, so many from side to side. They go on over the edges of the image. */
function spots(n) {
  const grid = Array.from({ length: n * n }, random);
  const at = (x, y) => grid[(y % n) * n + (x % n)];
  const mix = (a, b, t) => a + (b - a) * t * t * (3 - 2 * t);
  return (u, v) => {
    const [x, y] = [Math.floor(u * n), Math.floor(v * n)];
    const [s, t] = [u * n - x, v * n - y];
    return mix(mix(at(x, y), at(x + 1, y), s), mix(at(x, y + 1), at(x + 1, y + 1), s), t);
  };
}
const [large, middle, small, grain] = [4, 8, 16, 96].map(spots);
const scratches = Array.from({ length: 110 }, () => {
  const a = random() * TAU;
  const [x, y, along, deep] = [random(), random(), 0.03 + 0.16 * random(), random()];
  return { x, y, c: Math.cos(a), s: Math.sin(a), along, deep };
});
/** How deep the scratches are here, from 0 to 1 */
const scratched = (u, v) =>
  scratches.reduce((most, { x, y, c, s, along, deep }) => {
    const [dx, dy] = [u - x, v - y].map((d) => d - Math.round(d));
    const end = 1 - Math.abs(dx * c + dy * s) / along;
    const side = 1 - Math.abs(dy * c - dx * s) / 0.003;
    return end > 0 && side > 0 ? Math.max(most, Math.min(side * 2, 1) * (0.4 + 0.6 * deep)) : most;
  }, 0);
/** Metal that hands have touched: green is how rough it is, and blue how much of a metal. */
function worn(u, v) {
  const dull = 0.55 * large(u, v) + 0.28 * middle(u, v) + 0.17 * small(u, v);
  const rough = 0.2 + 0.65 * Math.max(dull - 0.42, 0) + 0.07 * (grain(u, v) - 0.5);
  return [1, Math.min(rough + 0.11 * scratched(u, v), 1), 1];
}

const brass = material("brass", {
  baseColorFactor: [0.86, 0.6, 0.27, 1],
  metallicFactor: 1,
  roughnessFactor: 1,
  metallicRoughnessTexture: image(worn, 512),
});
const steel = metal("steel", [0.72, 0.74, 0.76], 0.16);
const lacquer = coated("blue lacquer", { baseColorFactor: [0.008, 0.06, 0.085, 1] });
const red = coated("red lacquer", { baseColorFactor: [0.62, 0.035, 0.012, 1] });
const gas = coated("clouds", { baseColorTexture: image(clouds) });
const scale = material("dial", {
  baseColorTexture: image(dial),
  metallicFactor: 1,
  roughnessFactor: 0.34,
});
const lamp = clear("amber glass", [1, 0.8, 0.5]);
const sea = clear("green glass", [0.5, 0.93, 0.82]);

const mesh = (name, primitives) =>
  meshes.push({ name, primitives: primitives.map(([s, material]) => ({ ...s, material })) }) - 1;
/** A node with its children already in `nodes` */
const node = (name, more) => nodes.push({ name, ...more }) - 1;

/** Turns a node a whole number of times in a loop, so that the end is the start */
function turning(target, turns, start) {
  const count = Math.abs(turns) * 4 + 1;
  const times = Float32Array.from({ length: count }, (_, i) => (i / (count - 1)) * LOOP);
  const turned = Array.from({ length: count }, (_, i) => {
    const half = (start + Math.sign(turns) * i * QUARTER) / 2;
    return [0, Math.sin(half), 0, Math.cos(half)];
  });
  const input = m.numbers(times, "SCALAR", { min: [0], max: [LOOP] });
  const output = m.numbers(new Float32Array(turned.flat()), "VEC4");
  samplers.push({ input, output, interpolation: "LINEAR" });
  channels.push({ sampler: samplers.length - 1, target: { node: target, path: "rotation" } });
  nodes[target].rotation = turned[0];
}

const big = ball(1, 64, 32);
const sphere = (name, material, r, more) =>
  node(name, { mesh: mesh(name, [[big, material]]), scale: [r, r, r], ...more });
/** A rod from the axis to the outside, along +X */
const LYING = [0, 0, -Math.SQRT1_2, Math.SQRT1_2];

/** An arm at a height, with its gear, a weight at the short end, and a planet on a pin */
function arm({ name, wheel, reach, lift, turns, start, planet }) {
  const { height } = wheel;
  const hub = lathe(disc(0.0135, -0.0045, 0.009, 0.002), 40, { height });
  const cup = lathe(disc(0.0062, -0.0062, 0.0115, 0.0024), 28);
  const weight = lathe(disc(0.0105, -0.007, 0.014, 0.004), 32);
  const turner = node(name, {
    translation: [0, height, 0],
    children: [
      node(`${name} gear`, {
        mesh: mesh(`${name} gear`, [
          [gear(wheel), brass],
          [hub, brass],
        ]),
      }),
      node(`${name} rod`, {
        mesh: mesh(`${name} rod`, [[rod(0.0026, 0, reach + 0.045), brass]]),
        translation: [-0.045, 0, 0],
        rotation: LYING,
      }),
      node(`${name} weight`, {
        mesh: mesh(`${name} weight`, [[weight, brass]]),
        translation: [-0.045, 0, 0],
        rotation: LYING,
      }),
      node(`${name} pin`, {
        mesh: mesh(`${name} pin`, [
          [rod(0.0022, 0, lift), brass],
          [cup, brass],
        ]),
        translation: [reach, 0, 0],
      }),
      ...planet([reach, lift, 0]),
    ],
  });
  turning(turner, turns, start);
  return turner;
}

const base = lathe([
  [
    [0, 0],
    [0.102, 0],
  ],
  [...arc(0.102, 0.006, 0.006, -QUARTER, QUARTER, 8), [0.099, 0.0135]],
  [
    [0.099, 0.0135],
    [0.0965, 0.017],
    [0.0905, 0.021],
    [0.0885, 0.026],
  ],
  [...arc(0.084, 0.0275, 0.0045, 0, QUARTER, 6), [0.079, 0.032]],
  [
    [0.079, 0.032],
    [0, 0.032],
  ],
]);
const feet = torus(0.0995, 0.0042);
const plate = lathe(
  [
    [
      [PLATE.r, 0.0325],
      [PLATE.r, PLATE.top],
    ],
    [
      [PLATE.r, PLATE.top],
      [0.052, PLATE.top],
    ],
  ],
  72,
  { repeat: 36 },
);
const collar = lathe(disc(0.05, 0.032, 0.0052, 0.0018), 72, { height: 0 });
const profile = [
  arc(0.02, 0.0415, 0.0045, -QUARTER, QUARTER, 8),
  [
    [0.019, 0.046],
    [0.0125, 0.052],
    [0.0092, 0.061],
    [0.0082, 0.074],
  ],
  arc(0.0095, 0.0775, 0.0035, -QUARTER, QUARTER, 8),
  [
    [0.0072, 0.081],
    [0.0066, 0.11],
    [0.0066, 0.166],
  ],
  [...arc(0.0075, 0.168, 0.003, -QUARTER, QUARTER, 8), [0.0045, 0.173], [0.0045, 0.186]],
  [
    [0.0045, 0.184],
    [0.0135, 0.187],
    [0.0165, 0.1935],
    [0.0158, 0.1945],
  ],
];
const column = lathe(profile, 72, { height: 0 });
const stand = node("stand", {
  mesh: mesh("stand", [
    [base, lacquer],
    [plate, scale],
    [collar, brass],
    [column, brass],
  ]),
});
const foot = node("foot", { mesh: mesh("foot", [[feet, brass]]), translation: [0, 0.0135, 0] });
const glass = sphere("lamp", lamp, 0.0275, { translation: [0, 0.217, 0] });
const core = sphere("core", brass, 0.0085, { translation: [0, 0.217, 0] });
const stem = node("stem", { mesh: mesh("stem", [[rod(0.0022, 0.19, 0.212), brass]]) });

const arms = [
  arm({
    ...{ name: "first", wheel: WHEELS[0], reach: 0.064, lift: 0.045, turns: 5, start: 0.6 },
    planet: (translation) => [sphere("steel planet", steel, 0.0115, { translation })],
  }),
  arm({
    ...{ name: "second", wheel: WHEELS[1], reach: 0.106, lift: 0.056, turns: 3, start: 3.7 },
    planet: (translation) => [sphere("red planet", red, 0.0195, { translation })],
  }),
  arm({
    ...{ name: "third", wheel: WHEELS[2], reach: 0.154, lift: 0.066, turns: 2, start: 5.35 },
    planet(translation) {
      const moon = sphere("moon", steel, 0.0062, { translation: [0.0385, 0.004, 0] });
      const wire = node("wire", {
        mesh: mesh("wire", [[torus(0.0385, 0.0008), brass]]),
        translation: [0, 0.004, 0],
      });
      const around = node("moon path", { translation, children: [moon, wire] });
      turning(around, 7, 1);
      const inside = node("planet stem", {
        mesh: mesh("planet stem", [[rod(0.0018, -0.024, 0), brass]]),
        translation,
      });
      return [
        sphere("glass planet", sea, 0.0245, { translation }),
        sphere("planet core", brass, 0.0075, { translation }),
        ...[inside, around],
      ];
    },
  }),
  arm({
    ...{ name: "fourth", wheel: WHEELS[3], reach: 0.212, lift: 0.084, turns: 1, start: 2.35 },
    planet(translation) {
      const ring = lathe([
        arc(0.0535, 0, 0.0012, -TAU / 2, TAU / 2, 8),
        [
          [0.0455, -0.0008],
          [0.0505, -0.0008],
        ],
        [
          [0.0505, 0.0008],
          [0.0455, 0.0008],
        ],
      ]);
      const tilt = node("tilt", {
        translation,
        rotation: [
          Math.sin(0.2),
          0,
          Math.sin(0.12),
          Math.sqrt(1 - Math.sin(0.2) ** 2 - Math.sin(0.12) ** 2),
        ],
        children: [
          sphere("cloud planet", gas, 0.034),
          node("ring", { mesh: mesh("ring", [[ring, brass]]) }),
        ],
      });
      return [tilt];
    },
  }),
];

const out = join(import.meta.dirname, "../demo/src/orrery.glb");
const glb = m.glb({
  extensionsUsed: ["KHR_materials_clearcoat", "KHR_materials_transmission", "KHR_materials_ior"],
  scenes: [{ nodes: [stand, foot, glass, core, stem, ...arms] }],
  nodes,
  meshes,
  materials,
  textures,
  images,
  animations: [{ name: "orbits", samplers, channels }],
});
writeFileSync(out, glb);
console.log("demo/src/orrery.glb", glb.length, "bytes");
