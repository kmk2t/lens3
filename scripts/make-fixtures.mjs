// Makes the small models that the tests open, in fixtures/:  node scripts/make-fixtures.mjs
// They are in the repo, so this only has to run after a change here. It needs `cwebp`.
// fixtures/quad.ktx2 is made only when BASIS names a folder with basis_encoder.js and
// basis_encoder.wasm of https://github.com/BinomialLLC/basis_universal; otherwise it stays as it is.
import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import draco3d from "draco3d";
import { MeshoptEncoder } from "meshoptimizer/encoder";
import { Model, png } from "./gltf.mjs";
import * as splats from "./splats.mjs";

// The official decoder comes in two builds, with and without SIMD, and they round a few filtered
// numbers differently. We follow the one without (its C++ code), so make the package choose that.
const { validate } = WebAssembly;
WebAssembly.validate = () => false;
const { MeshoptDecoder } = await import("meshoptimizer/decoder");
WebAssembly.validate = validate;

const out = join(import.meta.dirname, "../fixtures");
mkdirSync(join(out, "outside/images"), { recursive: true });
const save = (name, data) => {
  writeFileSync(join(out, name), data);
  console.log(name, data.length, "bytes");
};
const f32 = (...v) => new Float32Array(v);

// The quad: 2 x 2 m, looking at +Z. Its image has a color in every quarter:
//   red | green
//   blue | white
const COLORS = [
  [1, 0, 0],
  [0, 1, 0],
  [0, 0, 1],
  [1, 1, 1],
];
const SIZE = 64;
const color = (u, v) => COLORS[(v >= 0.5 ? 2 : 0) + (u >= 0.5 ? 1 : 0)];
const image = png(SIZE, color);
const quad = {
  positions: f32(-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, 1, 0),
  normals: f32(0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0, 1),
  uvs: f32(0, 1, 1, 1, 1, 0, 0, 0),
  indices: new Uint16Array([0, 1, 2, 0, 2, 3]),
};
const UNLIT = { KHR_materials_unlit: {} };
const textured = (more) => ({
  name: "quarters",
  pbrMetallicRoughness: { baseColorTexture: { index: 0 }, metallicFactor: 0 },
  extensions: UNLIT,
  ...more,
});
/** A scene with one mesh. */
const one = (primitive, more) => ({
  scenes: [{ nodes: [0] }],
  nodes: [{ name: "quad", mesh: 0 }],
  meshes: [{ primitives: [{ material: 0, ...primitive }] }],
  ...more,
});
const embed = (model, bytes, mimeType, name) => ({
  name,
  bufferView: model.view(model.bytes(bytes)),
  mimeType,
});
const attributes = (m) => ({
  POSITION: m.numbers(quad.positions, "VEC3", { min: [-1, -1, 0], max: [1, 1, 0] }),
  NORMAL: m.numbers(quad.normals, "VEC3"),
  TEXCOORD_0: m.numbers(quad.uvs, "VEC2"),
});
const shape = (m) => ({
  attributes: attributes(m),
  indices: m.numbers(quad.indices, "SCALAR"),
});

function plain() {
  const m = new Model();
  return m.glb(
    one(shape(m), {
      materials: [textured()],
      textures: [{ source: 0 }],
      images: [embed(m, image, "image/png", "quarters")],
    }),
  );
}

function webp() {
  const file = join(out, "../.artifacts/quad.png");
  mkdirSync(join(file, ".."), { recursive: true });
  writeFileSync(file, image);
  const data = execFileSync("cwebp", ["-quiet", "-lossless", file, "-o", "-"]);
  const m = new Model();
  const extension = "EXT_texture_webp";
  return m.glb(
    one(shape(m), {
      extensionsUsed: [extension, "KHR_materials_unlit"],
      extensionsRequired: [extension],
      materials: [textured()],
      textures: [{ extensions: { [extension]: { source: 0 } } }],
      images: [embed(m, data, "image/webp", "quarters")],
    }),
  );
}

async function ktx2() {
  if (process.env.BASIS) {
    const require = createRequire(import.meta.url);
    const wasmBinary = readFileSync(join(process.env.BASIS, "basis_encoder.wasm"));
    const basis = await require(join(process.env.BASIS, "basis_encoder.js"))({ wasmBinary });
    basis.initializeBasis();
    const encoder = new basis.BasisEncoder();
    const pixels = new Uint8Array(SIZE * SIZE * 4);
    for (let i = 0; i < SIZE * SIZE; i++) {
      const rgb = color((i % SIZE) / SIZE, Math.floor(i / SIZE) / SIZE);
      pixels.set([...rgb.map((c) => c * 255), 255], i * 4);
    }
    encoder.setCreateKTX2File(true);
    encoder.setKTX2UASTCSupercompression(true);
    encoder.setKTX2SRGBTransferFunc(true);
    encoder.setSliceSourceImage(0, pixels, SIZE, SIZE, basis.ldr_image_type.cRGBA32.value);
    encoder.setUASTC(true);
    encoder.setPerceptual(true);
    const buffer = new Uint8Array(1 << 20);
    const length = encoder.encode(buffer);
    if (!length) throw new Error("the KTX2 image could not be made");
    save("quad.ktx2", buffer.subarray(0, length));
  }
  const m = new Model();
  const extension = "KHR_texture_basisu";
  return m.glb(
    one(shape(m), {
      extensionsUsed: [extension, "KHR_materials_unlit"],
      extensionsRequired: [extension],
      materials: [textured()],
      textures: [{ extensions: { [extension]: { source: 0 } } }],
      images: [embed(m, readFileSync(join(out, "quad.ktx2")), "image/ktx2", "quarters")],
    }),
  );
}

async function draco() {
  const codec = await draco3d.createEncoderModule();
  const [builder, encoder, mesh] = [new codec.MeshBuilder(), new codec.Encoder(), new codec.Mesh()];
  builder.AddFacesToMesh(mesh, 2, new Uint32Array(quad.indices));
  const add = (kind, parts, data) => builder.AddFloatAttributeToMesh(mesh, kind, 4, parts, data);
  const ids = {
    POSITION: add(codec.POSITION, 3, quad.positions),
    NORMAL: add(codec.NORMAL, 3, quad.normals),
    TEXCOORD_0: add(codec.TEX_COORD, 2, quad.uvs),
  };
  encoder.SetEncodingMethod(codec.MESH_EDGEBREAKER_ENCODING);
  encoder.SetAttributeQuantization(codec.POSITION, 14);
  encoder.SetAttributeQuantization(codec.NORMAL, 10);
  encoder.SetAttributeQuantization(codec.TEX_COORD, 12);
  const buffer = new codec.DracoInt8Array();
  const length = encoder.EncodeMeshToDracoBuffer(mesh, buffer);
  const data = Int8Array.from({ length }, (_, i) => buffer.GetValue(i));
  const m = new Model();
  const bufferView = m.view(m.bytes(data));
  const extension = "KHR_draco_mesh_compression";
  const bare = (array, type, more) => {
    const index = m.accessor(undefined, array, type, more);
    return index;
  };
  const primitive = {
    attributes: {
      POSITION: bare(quad.positions, "VEC3", { min: [-1, -1, 0], max: [1, 1, 0] }),
      NORMAL: bare(quad.normals, "VEC3"),
      TEXCOORD_0: bare(quad.uvs, "VEC2"),
    },
    indices: bare(quad.indices, "SCALAR"),
    extensions: { [extension]: { bufferView, attributes: ids } },
  };
  return m.glb(
    one(primitive, {
      extensionsUsed: [extension, "KHR_materials_unlit"],
      extensionsRequired: [extension],
      materials: [textured()],
      textures: [{ source: 0 }],
      images: [embed(m, image, "image/png", "quarters")],
    }),
  );
}

/** Like the output of gltfpack: small integers, and a second buffer for readers without the extension. */
function meshopt() {
  const m = new Model();
  const extension = "EXT_meshopt_compression";
  let fallback = 0;
  const pack = (data, count, byteStride, mode, filter) => {
    const bytes = new Uint8Array(data.buffer);
    const packed = MeshoptEncoder.encodeGltfBuffer(bytes, count, byteStride, mode);
    const byteLength = count * byteStride;
    const view = {
      ...{ buffer: 1, byteOffset: fallback, byteLength },
      ...(mode === "ATTRIBUTES" && { byteStride }),
      extensions: { [extension]: { ...m.bytes(packed), byteStride, count, mode, filter } },
    };
    fallback += (byteLength + 3) & ~3;
    return m.view(view);
  };
  const positions = new Int16Array(16);
  const uvs = new Uint16Array(8);
  for (let i = 0; i < 4; i++) {
    for (const k of [0, 1, 2]) positions[i * 4 + k] = quad.positions[i * 3 + k] * 32767;
    // The coordinates go only up to a quarter of the range; the texture transform brings them back.
    for (const k of [0, 1]) uvs[i * 2 + k] = quad.uvs[i * 2 + k] * 16383.75;
  }
  const normals = MeshoptEncoder.encodeFilterOct(
    Float32Array.from({ length: 16 }, (_, i) => (i % 4 === 2 ? 1 : 0)),
    ...[4, 4, 8],
  );
  const accessor = (bufferView, componentType, type, more) =>
    m.accessors.push({ bufferView, componentType, count: 4, type, ...more }) - 1;
  const normalized = true;
  const packed = {
    POSITION: accessor(pack(positions, 4, 8, "ATTRIBUTES"), 5122, "VEC3", {
      normalized,
      ...{ min: [-32767, -32767, 0], max: [32767, 32767, 0] },
    }),
    NORMAL: accessor(pack(normals, 4, 4, "ATTRIBUTES", "OCTAHEDRAL"), 5120, "VEC3", { normalized }),
    TEXCOORD_0: accessor(pack(uvs, 4, 4, "ATTRIBUTES"), 5123, "VEC2", { normalized }),
  };
  const indices = m.accessor(pack(quad.indices, 6, 2, "TRIANGLES"), quad.indices, "SCALAR");
  const KHR_texture_transform = { scale: [65535 / 16383.75, 65535 / 16383.75] };
  const baseColorTexture = { index: 0, extensions: { KHR_texture_transform } };
  return m.glb(
    one(
      { attributes: packed, indices },
      {
        extensionsUsed: [extension, "KHR_mesh_quantization", "KHR_texture_transform"],
        extensionsRequired: [extension, "KHR_mesh_quantization"],
        buffers: [{ byteLength: fallback, extensions: { [extension]: { fallback: true } } }],
        materials: [textured({ pbrMetallicRoughness: { baseColorTexture } })],
        textures: [{ source: 0 }],
        images: [embed(m, image, "image/png", "quarters")],
      },
    ),
  );
}

/** Data for every codec and filter, with what the official decoder makes of it. */
function meshoptCases() {
  let seed = 1;
  const random = (n) => {
    seed = (Math.imul(seed, 1103515245) + 12345) >>> 0;
    return (seed >>> 16) % n;
  };
  const cases = [];
  const add = (packed, count, stride, mode, filter) => {
    const expected = new Uint8Array(count * stride);
    MeshoptDecoder.decodeGltfBuffer(expected, count, stride, packed, mode, filter);
    const text = (b) => Buffer.from(b).toString("base64");
    cases.push({ mode, filter, count, stride, data: text(packed), expected: text(expected) });
  };
  for (const version of [0, 1]) {
    for (const [count, stride] of [
      [1, 4],
      [16, 12],
      [17, 8],
      [300, 16],
      [70, 64],
    ]) {
      const data = new Uint8Array(count * stride);
      for (let i = 0; i < count; i++) {
        for (let k = 0; k < stride; k++) {
          // Still, slow, fast and wild bytes, to get every way of packing.
          const last = i ? data[(i - 1) * stride + k] : 7;
          data[i * stride + k] = last + [0, random(2), random(9), random(256)][(k >> 2) % 4];
        }
      }
      for (const level of version ? [0, 2, 3] : [2]) {
        const packed = MeshoptEncoder.encodeVertexBufferLevel(data, count, stride, level, version);
        add(packed, count, stride, "ATTRIBUTES", "NONE");
      }
    }
  }
  // A grid, then triangles that have nothing to do with each other.
  const faces = [];
  for (let y = 0; y < 9; y++) {
    for (let x = 0; x < 9; x++) {
      const a = y * 10 + x;
      faces.push(a, a + 1, a + 10, a + 10, a + 1, a + 11);
    }
  }
  for (let i = 0; i < 90; i++) faces.push(random(5000));
  const indices = new Uint32Array(faces);
  for (const stride of [2, 4]) {
    const data = new Uint8Array((stride === 2 ? new Uint16Array(faces) : indices).buffer);
    const n = faces.length;
    add(MeshoptEncoder.encodeGltfBuffer(data, n, stride, "TRIANGLES"), n, stride, "TRIANGLES");
    add(MeshoptEncoder.encodeGltfBuffer(data, n, stride, "INDICES"), n, stride, "INDICES");
  }
  const count = 60;
  const directions = Float32Array.from({ length: count * 4 }, () => random(2001) / 1000 - 1);
  for (let i = 0; i < count; i++) {
    const v = directions.subarray(i * 4, i * 4 + 4);
    const length = Math.hypot(...v) || 1;
    v.forEach((x, k) => {
      v[k] = x / length;
    });
  }
  const unit3 = directions.map((_, i) => {
    const v = directions.subarray(i - (i % 4), i - (i % 4) + 3);
    return i % 4 === 3 ? 1 : directions[i] / (Math.hypot(...v) || 1);
  });
  const colors = directions.map((v) => Math.abs(v));
  const filtered = (bytes, stride, filter) =>
    add(
      MeshoptEncoder.encodeGltfBuffer(new Uint8Array(bytes.buffer), count, stride, "ATTRIBUTES"),
      ...[count, stride, "ATTRIBUTES", filter],
    );
  filtered(MeshoptEncoder.encodeFilterOct(unit3, count, 4, 8), 4, "OCTAHEDRAL");
  filtered(MeshoptEncoder.encodeFilterOct(unit3, count, 8, 12), 8, "OCTAHEDRAL");
  filtered(MeshoptEncoder.encodeFilterQuat(directions, count, 8, 14), 8, "QUATERNION");
  filtered(MeshoptEncoder.encodeFilterExp(directions, count, 16, 15), 16, "EXPONENTIAL");
  filtered(MeshoptEncoder.encodeFilterColor(colors, count, 4, 8), 4, "COLOR");
  filtered(MeshoptEncoder.encodeFilterColor(colors, count, 8, 12), 8, "COLOR");
  return `${JSON.stringify(cases, null, 1)}\n`;
}

function oldMaterial() {
  const m = new Model();
  const extension = "KHR_materials_pbrSpecularGlossiness";
  const material = {
    name: "old",
    extensions: {
      [extension]: { diffuseTexture: { index: 0 }, specularFactor: [0, 0, 0], glossinessFactor: 0 },
    },
  };
  return m.glb(
    one(shape(m), {
      extensionsUsed: [extension],
      materials: [material],
      textures: [{ source: 0 }],
      images: [embed(m, image, "image/png", "quarters")],
    }),
  );
}

/** The corners are at half the distance; the sparse part moves them out. */
function sparse() {
  const m = new Model();
  const indices = { bufferView: m.view(m.bytes(new Uint16Array([0, 1, 2, 3]))) };
  const values = { bufferView: m.view(m.bytes(quad.positions)) };
  const POSITION = m.numbers(
    quad.positions.map((v) => v / 2),
    "VEC3",
    {
      ...{ min: [-1, -1, 0], max: [1, 1, 0] },
      sparse: { count: 4, indices: { ...indices, componentType: 5123 }, values },
    },
  );
  const rest = shape(m);
  return m.glb(
    one(
      { ...rest, attributes: { ...rest.attributes, POSITION } },
      {
        materials: [textured()],
        textures: [{ source: 0 }],
        images: [embed(m, image, "image/png", "quarters")],
      },
    ),
  );
}

function dataUris() {
  const m = new Model();
  const primitive = shape(m);
  const uri = (type, bytes) => `data:${type};base64,${Buffer.from(bytes).toString("base64")}`;
  return m.gltf(
    one(primitive, {
      materials: [textured()],
      textures: [{ source: 0 }],
      images: [{ uri: uri("image/png", image) }],
    }),
    uri("application/octet-stream", m.data),
  );
}

function outside() {
  const m = new Model();
  const primitive = shape(m);
  const text = m.gltf(
    one(primitive, {
      materials: [textured()],
      textures: [{ source: 0 }],
      images: [{ uri: "images/four%20colors.png" }],
    }),
    "outside.bin",
  );
  save("outside/outside.gltf", text);
  save("outside/outside.bin", m.data);
  save("outside/images/four colors.png", image);
}

function sphere(m) {
  const [across, down] = [48, 24];
  const [points, uvs, faces] = [[], [], []];
  for (let j = 0; j <= down; j++) {
    for (let i = 0; i <= across; i++) {
      const [a, b] = [(i / across) * Math.PI * 2, (j / down) * Math.PI];
      points.push(Math.sin(b) * Math.sin(a), Math.cos(b), Math.sin(b) * Math.cos(a));
      uvs.push(i / across, j / down);
      if (i === across || j === down) continue;
      const k = j * (across + 1) + i;
      if (j > 0) faces.push(k, k + across + 1, k + 1);
      if (j < down - 1) faces.push(k + 1, k + across + 1, k + across + 2);
    }
  }
  const positions = f32(...points);
  const attributes = {
    POSITION: m.numbers(positions, "VEC3", { min: [-1, -1, -1], max: [1, 1, 1] }),
    NORMAL: m.numbers(positions, "VEC3"),
  };
  const indices = m.numbers(new Uint16Array(faces), "SCALAR");
  return { attributes, indices, uvs: () => m.numbers(f32(...uvs), "VEC2") };
}

/** Three balls of bare grey metal with a radius of 1 m, side by side: smooth, half rough and rough */
function balls() {
  const m = new Model();
  const { attributes, indices } = sphere(m);
  const kinds = [0.2, 0.5, 1];
  return m.glb({
    scenes: [{ nodes: kinds.map((_, i) => i) }],
    nodes: kinds.map((_, mesh) => ({ mesh, translation: [(mesh - 1) * 2.5, 0, 0] })),
    meshes: kinds.map((_, material) => ({ primitives: [{ attributes, indices, material }] })),
    materials: kinds.map((roughnessFactor) => ({
      name: `metal ${roughnessFactor}`,
      pbrMetallicRoughness: {
        baseColorFactor: [0.5, 0.5, 0.5, 1],
        metallicFactor: 1,
        roughnessFactor,
      },
    })),
  });
}

function coat() {
  const m = new Model();
  const ball = sphere(m);
  const attributes = { ...ball.attributes, TEXCOORD_0: ball.uvs() };
  const maps = [
    png(SIZE, (_, v) => (v < 0.5 ? [1, 0, 0] : [0, 1, 1])),
    png(SIZE, (_, v) => (v < 0.5 ? [1, 0, 1] : [0, 1, 0])),
    png(SIZE, () => [0.5, 0.75, 0.933]),
  ];
  const black = { baseColorFactor: [0, 0, 0, 1], metallicFactor: 0, roughnessFactor: 1 };
  const red = { baseColorFactor: [1, 0, 0, 1], metallicFactor: 1, roughnessFactor: 0 };
  const coated = (name, more, pbrMetallicRoughness = black) => ({
    name,
    pbrMetallicRoughness,
    extensions: {
      KHR_materials_clearcoat: { clearcoatFactor: 1, clearcoatRoughnessFactor: 0, ...more },
    },
  });
  const materials = [
    coated("gloss"),
    coated("satin", { clearcoatRoughnessFactor: 0.6 }),
    coated("off", { clearcoatFactor: 0 }),
    coated("strength map", { clearcoatTexture: { index: 0 } }),
    coated("roughness map", {
      clearcoatRoughnessFactor: 0.8,
      clearcoatRoughnessTexture: { index: 1 },
    }),
    coated("normal map", { clearcoatNormalTexture: { index: 2 } }, red),
  ];
  return m.glb({
    extensionsUsed: ["KHR_materials_clearcoat"],
    scenes: [{ nodes: materials.map((_, i) => i) }],
    nodes: materials.map((_, mesh) => ({ mesh, translation: [(mesh - 2.5) * 2.5, 0, 0] })),
    meshes: materials.map((_, material) => ({
      primitives: [{ attributes, indices: ball.indices, material }],
    })),
    materials,
    textures: maps.map((_, source) => ({ source })),
    images: maps.map((map, i) => embed(m, map, "image/png", `coat ${i}`)),
  });
}

/**
 * Panes of glass, 4 m apart. Behind each of them, 0.25 m away, are 8 stripes from left to right:
 * red, green, blue, white, and the same again.
 */
function glass() {
  const m = new Model();
  const pane = shape(m);
  const maps = [
    png(SIZE, (u) => COLORS[Math.floor(u * 8) % 4]),
    png(SIZE, (_, v) => (v < 0.5 ? [1, 0, 0] : [0, 1, 1])),
    png(SIZE, (_, v) => (v < 0.5 ? [1, 0.25, 1] : [0, 1, 0])),
  ];
  const clear = (name, roughnessFactor, { transmission, volume, ior } = {}) => ({
    name,
    pbrMetallicRoughness: { metallicFactor: 0, roughnessFactor },
    extensions: {
      KHR_materials_transmission: { transmissionFactor: 1, ...transmission },
      KHR_materials_volume: volume,
      KHR_materials_ior: ior && { ior },
    },
  });
  const volume = { thicknessFactor: 0.5 };
  const red = { attenuationDistance: 0.5, attenuationColor: [0.9, 0.2, 0.2] };
  const materials = [
    clear("thin", 0),
    clear("thick", 0, { volume }),
    clear("rough", 0.5),
    clear("tinted", 0, { volume: { ...volume, ...red, thicknessTexture: { index: 2 } } }),
    clear("transmission map", 0, { transmission: { transmissionTexture: { index: 1 } } }),
    clear("not bending", 0.5, { volume, ior: 1 }),
  ];
  const stripes = textured({ name: "stripes" });
  const nodes = materials.flatMap(({ name }, i) => [
    { name, mesh: i, translation: [4 * i, 0, 0] },
    { name: "stripes", mesh: materials.length, translation: [4 * i, 0, -0.25] },
  ]);
  return m.glb({
    extensionsUsed: [
      "KHR_materials_unlit",
      "KHR_materials_transmission",
      "KHR_materials_volume",
      "KHR_materials_ior",
    ],
    scenes: [{ nodes: nodes.map((_, i) => i) }],
    nodes,
    meshes: [...materials, stripes].map((_, material) => ({ primitives: [{ ...pane, material }] })),
    materials: [...materials, stripes],
    textures: maps.map((_, source) => ({ source })),
    images: maps.map((map, i) => embed(m, map, "image/png", `glass ${i}`)),
  });
}

/**
 * A box of 1 x 2 x 0.5 m on two bones, under an armature that is scaled by 100. The upper bone
 * stands 0.5 m higher than where the box was bound to it, so the box is 2.5 m high.
 */
function bones() {
  const m = new Model();
  const corners = [];
  for (const y of [0, 2]) {
    for (const [x, z] of [
      [-0.5, -0.25],
      [0.5, -0.25],
      [0.5, 0.25],
      [-0.5, 0.25],
    ]) {
      corners.push(x, y, z);
    }
  }
  const sides = [0, 1, 2, 3].flatMap((i) => {
    const j = (i + 1) % 4;
    return [i, i + 4, j, j, i + 4, j + 4];
  });
  const faces = [...[0, 1, 2, 0, 2, 3], ...[4, 6, 5, 4, 7, 6], ...sides];
  const bind = (y) => [0.01, 0, 0, 0, 0, 0.01, 0, 0, 0, 0, 0.01, 0, 0, -y / 100, 0, 1];
  const upper = [0, 0, 0, 0, 1, 1, 1, 1];
  const primitive = {
    attributes: {
      POSITION: m.numbers(f32(...corners), "VEC3", { min: [-0.5, 0, -0.25], max: [0.5, 2, 0.25] }),
      JOINTS_0: m.numbers(new Uint8Array(upper.flatMap((j) => [j, 0, 0, 0])), "VEC4"),
      WEIGHTS_0: m.numbers(f32(...upper.flatMap(() => [1, 0, 0, 0])), "VEC4"),
    },
    indices: m.numbers(new Uint16Array(faces), "SCALAR"),
  };
  const inverseBindMatrices = m.numbers(f32(...bind(0), ...bind(1)), "MAT4");
  return m.glb({
    scenes: [{ nodes: [0] }],
    nodes: [
      { name: "Armature", scale: [100, 100, 100], children: [1, 3] },
      { name: "lower", children: [2] },
      { name: "upper", translation: [0, 0.015, 0] },
      { name: "box", mesh: 0, skin: 0 },
    ],
    skins: [{ joints: [1, 2], inverseBindMatrices }],
    meshes: [{ primitives: [{ ...primitive, material: 0 }] }],
    materials: [{ name: "grey", doubleSided: true }],
  });
}

/**
 * A chair of boxes, and next to it what is hard to edit: a crate in a group that is scaled unevenly,
 * a lamp whose place is a matrix, and a gift without a name. The JSON has things that nobody knows.
 * `plain` is the chair alone, for someone who has no model at hand: the page opens it as a sample.
 */
function chair(plain = false) {
  const m = new Model();
  const [points, normals, faces] = [[], [], []];
  for (const axis of [0, 1, 2]) {
    for (const side of [-1, 1]) {
      const first = points.length / 3;
      for (const [a, b] of [
        [-1, -1],
        [side, -side],
        [1, 1],
        [-side, side],
      ]) {
        const at = [side / 2, a / 2, b / 2];
        for (const k of [0, 1, 2]) {
          points.push(at[(k - axis + 3) % 3]);
          normals.push(k === axis ? side : 0);
        }
      }
      faces.push(...[0, 1, 2, 0, 2, 3].map((i) => first + i));
    }
  }
  const half = [0.5, 0.5, 0.5];
  const attributes = {
    POSITION: m.numbers(f32(...points), "VEC3", { min: half.map((v) => -v), max: half }),
    NORMAL: m.numbers(f32(...normals), "VEC3"),
  };
  const indices = m.numbers(new Uint16Array(faces), "SCALAR");
  const paint = (name, ...rgb) => ({
    name,
    pbrMetallicRoughness: { baseColorFactor: [...rgb, 1], metallicFactor: 0 },
  });
  const about = (axis, angle) => [
    ...[0, 1, 2].map((k) => (k === axis ? Math.sin(angle / 2) : 0)),
    Math.cos(angle / 2),
  ];
  const box = (name, mesh, translation, scale, more) => ({
    ...{ name, mesh, translation, scale },
    ...more,
  });
  const EXAMPLE_note = { text: "nobody knows this" };
  const legs = [
    [-0.42, -0.42],
    [0.42, -0.42],
    [-0.42, 0.42],
    [0.42, 0.42],
  ];
  const [cos, sin] = [Math.cos(0.4), Math.sin(0.4)];
  const materials = [
    paint("fabric", 0.1, 0.35, 0.55),
    paint("wood", 0.5, 0.25, 0.1),
    paint("paper", 0.85, 0.7, 0.3),
  ];
  const meshes = [0, 1, 2].map((material) => ({ primitives: [{ attributes, indices, material }] }));
  if (plain) {
    return m.glb({
      scenes: [{ nodes: [0] }],
      nodes: [
        { name: "Chair", children: [1, 2, 3, 4, 5, 6, 7] },
        box("Seat", 0, [0, 0.5, 0], [1, 0.12, 1]),
        box("Back", 0, [0, 1.05, -0.45], [1, 0.95, 0.1]),
        ...legs.map(([x, z], i) => box(`Leg ${i + 1}`, 1, [x, 0.22, z], [0.08, 0.44, 0.08])),
        box("Book", 2, [-0.2, 0.6, 0.15], [0.4, 0.08, 0.3], { rotation: about(1, 0.4) }),
      ],
      meshes,
      materials,
    });
  }
  return m.glb({
    extensionsUsed: ["EXAMPLE_note"],
    extensions: { EXAMPLE_note },
    extras: { shop: "miru3d" },
    scenes: [
      { name: "shown", nodes: [0] },
      { name: "other", nodes: [12] },
    ],
    nodes: [
      { name: "Furniture", children: [1, 8, 10, 11], extras: { price: 120 } },
      { name: "Chair", children: [2, 3, 4, 5, 6, 7] },
      box("Seat", 0, [0, 0.5, 0], [1, 0.12, 1], { extensions: { EXAMPLE_note } }),
      box("Back", 0, [0, 1.05, -0.45], [1, 0.95, 0.1], { extras: { washable: true } }),
      ...legs.map(([x, z], i) => box(`Leg ${i + 1}`, 1, [x, 0.22, z], [0.08, 0.44, 0.08])),
      {
        ...{ name: "Squeezed", children: [9], translation: [1.2, 0.4, 0] },
        ...{ rotation: about(2, 0.5), scale: [0.4, 1.1, 0.7] },
      },
      box("Crate", 1, [0, 0, 0], [0.8, 0.6, 0.8], { rotation: about(1, 0.7) }),
      {
        ...{ name: "Lamp", mesh: 2 },
        // Turned around Z, and longer on one axis
        matrix: [
          ...[0.3 * cos, 0.3 * sin, 0, 0],
          ...[-0.9 * sin, 0.9 * cos, 0, 0],
          ...[0, 0, 0.3, 0],
          ...[-1.2, 0.5, 0, 1],
        ],
      },
      { mesh: 2, translation: [-0.35, 0.64, 0.3], scale: [0.16, 0.16, 0.16] },
      { name: "elsewhere", mesh: 0 },
    ],
    meshes,
    materials,
  });
}

/**
 * Five small squares in a row, from left to right. "all" (2 s) moves them up in the three ways, turns
 * one and morphs one; "first only" (1 s) moves the first one.
 */
function moves() {
  const m = new Model();
  const s = 0.4;
  const square = f32(-s, -s, 0, s, -s, 0, s, s, 0, -s, s, 0);
  const POSITION = m.numbers(square, "VEC3", { min: [-s, -s, 0], max: [s, s, 0] });
  const indices = m.numbers(quad.indices, "SCALAR");
  const up = m.numbers(f32(0, 2, 0, 0, 2, 0, 0, 2, 0, 0, 2, 0), "VEC3");
  const right = m.numbers(f32(1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0), "VEC3");
  const paint = (...rgb) => ({
    pbrMetallicRoughness: { baseColorFactor: [...rgb, 1] },
    extensions: UNLIT,
  });
  const mesh = (material, more) => ({
    primitives: [{ attributes: { POSITION }, indices, material, ...more }],
  });
  const times = m.numbers(f32(0, 1, 2), "SCALAR", { min: [0], max: [2] });
  const short = m.numbers(f32(0, 1), "SCALAR", { min: [0], max: [1] });
  const at = (x, y) => [x, y, 0];
  const half = Math.SQRT1_2;
  const channel = (sampler, node, path) => ({ sampler, target: { node, path } });
  const samplers = [
    { input: times, output: m.numbers(f32(...at(-4, 0), ...at(-4, 2), ...at(-4, 1)), "VEC3") },
    {
      ...{ input: times, interpolation: "STEP" },
      output: m.numbers(f32(...at(-2, 0), ...at(-2, 2), ...at(-2, 1)), "VEC3"),
    },
    {
      ...{ input: times, interpolation: "CUBICSPLINE" },
      output: m.numbers(
        f32(
          ...[...at(0, 0), ...at(0, 0), ...at(0, 2)],
          ...[...at(0, 0), ...at(0, 2), ...at(0, 0)],
          ...[...at(0, -4), ...at(0, 1), ...at(0, 0)],
        ),
        "VEC3",
      ),
    },
    { input: times, output: m.numbers(f32(0, 0, 0, 1, 0, 0, half, half, 0, 0, 1, 0), "VEC4") },
    { input: times, output: m.numbers(f32(0, 0, 1, 0, 0.5, 1), "SCALAR") },
  ];
  const paths = ["translation", "translation", "translation", "rotation", "weights"];
  return m.glb({
    extensionsUsed: ["KHR_materials_unlit"],
    scenes: [{ nodes: [0, 1, 2, 3, 4] }],
    nodes: [-4, -2, 0, 2, 4].map((x, i) => ({ mesh: i, translation: at(x, 0) })),
    meshes: [
      ...[0, 1, 2, 3].map((i) => mesh(i)),
      { ...mesh(4, { targets: [{ POSITION: up }, { POSITION: right }] }), weights: [0, 0] },
    ],
    materials: [paint(1, 0, 0), paint(0, 1, 0), paint(0, 0, 1), paint(1, 1, 0), paint(1, 0, 1)].map(
      (material, i) => ({ name: `paint ${i + 1}`, ...material }),
    ),
    animations: [
      { name: "all", samplers, channels: paths.map((path, i) => channel(i, i, path)) },
      {
        name: "first only",
        samplers: [{ input: short, output: m.numbers(f32(...at(-4, 0), ...at(-4, 3)), "VEC3") }],
        channels: [channel(0, 0, "translation")],
      },
    ],
  });
}

await MeshoptEncoder.ready;
await MeshoptDecoder.ready;
// Six splats, with a color in every quarter as the quad has it. In the middle, a yellow one is in
// front of a purple one. The last one is long, points to the top right, and is different from every
// side.
const round = (place, color, size = 0.25) => ({
  ...{ place, color, size: [size, size, size], turn: [0, 0, 0, 1], opacity: 1 },
  shine: Array(15).fill([0, 0, 0]),
});
const few = [
  round([-1, 1, 0], COLORS[0]),
  round([1, 1, 0], COLORS[1]),
  round([-1, -1, 0], COLORS[2]),
  round([1, -1, 0], COLORS[3]),
  round([0, 0, -0.5], [0.5, 0, 1], 0.2),
  round([0, 0, 0.5], [1, 1, 0], 0.2),
  {
    ...round([0, 2, 0], [0.1, 0.3, 0.2]),
    size: [0.5, 0.1, 0.05],
    turn: [0, 0, Math.sin(Math.PI / 12), Math.cos(Math.PI / 12)],
    shine: Array.from({ length: 15 }, (_, i) => [0, 1, 2].map((c) => Math.sin(i * 3 + c * 2) / 4)),
  },
];
save("splats.ply", splats.ply(few));
save("splats-packed.ply", splats.packedPly(few));
save("splats.splat", splats.splat(few));
save("splats.spz", splats.spz(few));
save("splats-2.spz", splats.spz(few, 2));
save("splats-4.spz", splats.spz(few, 4));
save("splats.glb", splats.glb(few, 4));
save("quad.glb", plain());
save("webp.glb", webp());
save("ktx2.glb", await ktx2());
save("draco.glb", await draco());
save("meshopt.glb", meshopt());
save("meshopt.json", meshoptCases());
save("old-material.glb", oldMaterial());
save("sparse.glb", sparse());
save("data.gltf", dataUris());
outside();
save("balls.glb", balls());
save("coat.glb", coat());
save("glass.glb", glass());
save("bones.glb", bones());
save("moves.glb", moves());
save("chair.glb", chair());
save("../packages/app/src/sample.glb", chair(true));
