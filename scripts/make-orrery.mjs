// Makes one of the models of the demo page, demo/src/orrery.glb:  node scripts/make-orrery.mjs
// A small machine of brass that turns four planets around a lamp of glass. Each part shows something of
// the viewer: bare metal, glass with a tint, a clear coat, an image, and an animation without a seam.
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

/** A shape from points with their normals, and faces that count from 0 */
function shape(points, normals, faces, uvs) {
  const [min, max] = [Math.min, Math.max].map((f) =>
    [0, 1, 2].map((a) =>
      points.reduce((m, p) => f(m, Math.fround(p[a])), Math.fround(points[0][a])),
    ),
  );
  const indices = points.length > 65535 ? Uint32Array : Uint16Array;
  return {
    attributes: {
      POSITION: m.numbers(new Float32Array(points.flat()), "VEC3", { min, max }),
      NORMAL: m.numbers(new Float32Array(normals.flat()), "VEC3"),
      ...(uvs && { TEXCOORD_0: m.numbers(new Float32Array(uvs.flat()), "VEC2") }),
    },
    indices: m.numbers(new indices(faces), "SCALAR"),
  };
}

/**
 * Turns outlines around the Y axis. Each one is a list of [radius, height] from the bottom to the top
 * of the outside, and is smooth in itself. Between two of them is an edge. `repeat` is how often
 * the image of the material goes around.
 */
function lathe(outlines, across = 72, repeat = 0) {
  const [points, normals, faces, uvs] = [[], [], [], []];
  for (const line of outlines) {
    const first = points.length;
    line.forEach(([r, y], j) => {
      const [a, b] = [line[Math.max(j - 1, 0)], line[Math.min(j + 1, line.length - 1)]];
      const [nr, ny] = unit([b[1] - a[1], a[0] - b[0]]);
      for (let i = 0; i <= across; i++) {
        const [s, c] = [Math.sin((i / across) * TAU), Math.cos((i / across) * TAU)];
        points.push([r * s, y, r * c]);
        normals.push([nr * s, ny, nr * c]);
        uvs.push([(i / across) * repeat, 1 - j / (line.length - 1)]);
        if (i === across || j === line.length - 1) continue;
        const k = first + j * (across + 1) + i;
        faces.push(k, k + 1, k + across + 2, k, k + across + 2, k + across + 1);
      }
    });
  }
  return shape(points, normals, faces, repeat ? uvs : undefined);
}

/** A part of a circle as an outline, from one angle to another. 0 is to the outside, a quarter is up. */
const arc = (r, y, radius, from, to, steps = 8) =>
  Array.from({ length: steps + 1 }, (_, i) => {
    const a = from + ((to - from) * i) / steps;
    return [Math.max(r + radius * Math.cos(a), 0), y + radius * Math.sin(a)];
  });
const QUARTER = TAU / 4;
/** A disc with round edges, which catch the light */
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
const ball = (r, across, steps) => lathe([arc(0, 0, r, -QUARTER, QUARTER, steps)], across, 1);
const torus = (r, thick, across = 96) => lathe([arc(r, 0, thick, -TAU / 2, TAU / 2, 10)], across);

/** A wheel with teeth, flat on the floor */
function gear(teeth, r, height, hole) {
  const depth = 0.0042;
  const [points, normals, faces] = [[], [], []];
  const rim = Array.from({ length: teeth * 4 }, (_, i) => {
    const a = ((Math.floor(i / 4) + [0.06, 0.2, 0.44, 0.58][i % 4]) / teeth) * TAU;
    const at = i % 4 === 1 || i % 4 === 2 ? r : r - depth;
    return [Math.sin(a) * at, Math.cos(a) * at];
  });
  const inner = rim.map(([x, z]) => unit([x, z]).map((v) => v * hole));
  for (const [y, up] of [
    [height, 1],
    [0, -1],
  ]) {
    const first = points.length;
    for (const [x, z] of [...rim, ...inner]) {
      points.push([x, y, z]);
      normals.push([0, up, 0]);
    }
    rim.forEach((_, i) => {
      const [a, b] = [i, (i + 1) % rim.length];
      const quad = [a, b, b + rim.length, a, b + rim.length, a + rim.length].map((k) => k + first);
      faces.push(...(up > 0 ? quad : quad.reverse()));
    });
  }
  rim.forEach(([x, z], i) => {
    const [x2, z2] = rim[(i + 1) % rim.length];
    const normal = unit([z - z2, 0, x2 - x]);
    const first = points.length;
    points.push([x, 0, z], [x2, 0, z2], [x2, height, z2], [x, height, z]);
    normals.push(normal, normal, normal, normal);
    faces.push(...[0, 1, 2, 0, 2, 3].map((k) => k + first));
  });
  return shape(points, normals, faces);
}

const materials = [];
const textures = [];
const images = [];
function image(pixel) {
  const bufferView = m.view(m.bytes(png(256, pixel)));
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
// The thickness is that of a ball with a radius of 1, and is resized with it.
const clear = (name, thicknessFactor, attenuationColor, attenuationDistance) =>
  material(
    name,
    { metallicFactor: 0, roughnessFactor: 0.02 },
    {
      KHR_materials_transmission: { transmissionFactor: 1 },
      KHR_materials_volume: { thicknessFactor, attenuationColor, attenuationDistance },
      KHR_materials_ior: { ior: 1.45 },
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

const brass = metal("brass", [0.83, 0.56, 0.23], 0.24);
const steel = metal("steel", [0.72, 0.74, 0.76], 0.16);
const lacquer = coated("blue lacquer", { baseColorFactor: [0.008, 0.06, 0.085, 1] });
const red = coated("red lacquer", { baseColorFactor: [0.62, 0.035, 0.012, 1] });
const gas = coated("clouds", { baseColorTexture: image(clouds) });
const scale = material("dial", {
  baseColorTexture: image(dial),
  metallicFactor: 1,
  roughnessFactor: 0.34,
});
const lamp = clear("amber glass", 1.6, [1, 0.5, 0.1], 0.03);
const sea = clear("green glass", 1.6, [0.08, 0.66, 0.5], 0.03);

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
function arm({ name, height, reach, lift, turns, start, teeth, wheel, planet }) {
  const rod = lathe(
    [
      arc(0.0026, 0, 0, 0, 0, 1)
        .slice(0, 1)
        .concat([[0.0026, reach + 0.045]]),
    ],
    16,
  );
  const pin = lathe(
    [
      [
        [0.0022, 0],
        [0.0022, lift],
      ],
    ],
    16,
  );
  const hub = lathe(disc(0.0135, -0.0045, 0.009, 0.002), 40);
  const cup = lathe(disc(0.0062, -0.0062, 0.0115, 0.0024), 28);
  const weight = lathe(disc(0.0105, -0.007, 0.014, 0.004), 32);
  const turner = node(name, {
    translation: [0, height, 0],
    children: [
      node(`${name} gear`, {
        mesh: mesh(`${name} gear`, [
          [gear(teeth, wheel, 0.0042, 0.006), brass],
          [hub, brass],
        ]),
      }),
      node(`${name} rod`, {
        mesh: mesh(`${name} rod`, [[rod, brass]]),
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
          [pin, brass],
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
      [0.0755, 0.0325],
      [0.0755, 0.0345],
    ],
    [
      [0.0755, 0.0345],
      [0.052, 0.0345],
    ],
  ],
  72,
  36,
);
const collar = lathe(disc(0.05, 0.032, 0.0052, 0.0018));
const column = lathe([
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
]);
const stand = node("stand", {
  mesh: mesh("stand", [
    [base, lacquer],
    [plate, scale],
    [collar, brass],
    [column, brass],
  ]),
});
const foot = node("foot", { mesh: mesh("foot", [[feet, brass]]), translation: [0, 0.0135, 0] });
const light = sphere("lamp", lamp, 0.0275, { translation: [0, 0.217, 0] });
const core = sphere("core", brass, 0.009, { translation: [0, 0.217, 0] });

const arms = [
  arm({
    ...{ name: "first", height: 0.1555, reach: 0.064, lift: 0.045, turns: 5, start: 0.6 },
    ...{ teeth: 20, wheel: 0.0215 },
    planet: (translation) => [sphere("steel planet", steel, 0.0115, { translation })],
  }),
  arm({
    ...{ name: "second", height: 0.1365, reach: 0.106, lift: 0.056, turns: 3, start: 3.7 },
    ...{ teeth: 26, wheel: 0.0275 },
    planet: (translation) => [sphere("red planet", red, 0.0195, { translation })],
  }),
  arm({
    ...{ name: "third", height: 0.1175, reach: 0.154, lift: 0.066, turns: 2, start: 5.35 },
    ...{ teeth: 32, wheel: 0.0335 },
    planet(translation) {
      const moon = sphere("moon", steel, 0.0062, { translation: [0.0385, 0.004, 0] });
      const wire = node("wire", {
        mesh: mesh("wire", [[torus(0.0385, 0.0008), brass]]),
        translation: [0, 0.004, 0],
      });
      const around = node("moon path", { translation, children: [moon, wire] });
      turning(around, 7, 1);
      return [sphere("glass planet", sea, 0.0245, { translation }), around];
    },
  }),
  arm({
    ...{ name: "fourth", height: 0.0985, reach: 0.212, lift: 0.084, turns: 1, start: 2.35 },
    ...{ teeth: 38, wheel: 0.0395 },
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
  extensionsUsed: [
    "KHR_materials_clearcoat",
    "KHR_materials_transmission",
    "KHR_materials_volume",
    "KHR_materials_ior",
  ],
  scenes: [{ nodes: [stand, foot, light, core, ...arms] }],
  nodes,
  meshes,
  materials,
  textures,
  images,
  animations: [{ name: "orbits", samplers, channels }],
});
writeFileSync(out, glb);
console.log("demo/src/orrery.glb", glb.length, "bytes");
