// Makes the models for the benchmark. They are the same in every run, and come in two sizes where it
// matters how the time grows: the second has four times as much.
import { deflateRawSync } from "node:zlib";
import draco3d from "draco3d";
import { MeshoptEncoder } from "meshoptimizer/encoder";
import { Model, png } from "../scripts/gltf.mjs";
import * as splats from "../scripts/splats.mjs";

const TAU = Math.PI * 2;

/** A bumpy ring of about `triangles` triangles */
function ring(triangles, { radius = 1, at = [0, 0, 0] } = {}) {
  const nv = Math.max(3, Math.round(Math.sqrt(triangles / 8)));
  const nu = Math.max(3, Math.round(triangles / 2 / nv));
  const count = (nu + 1) * (nv + 1);
  const positions = new Float32Array(count * 3);
  const normals = new Float32Array(count * 3);
  const uvs = new Float32Array(count * 2);
  for (let j = 0, k = 0; j <= nv; j++) {
    for (let i = 0; i <= nu; i++, k++) {
      const [a, b] = [(i / nu) * TAU, (j / nv) * TAU];
      const r = (0.3 + 0.01 * Math.sin(a * 40) * Math.sin(b * 6)) * radius;
      const out = radius + r * Math.cos(b);
      positions.set(
        [at[0] + out * Math.cos(a), at[1] + r * Math.sin(b), at[2] + out * Math.sin(a)],
        k * 3,
      );
      normals.set([Math.cos(b) * Math.cos(a), Math.sin(b), Math.cos(b) * Math.sin(a)], k * 3);
      uvs.set([(i / nu) * 4, j / nv], k * 2);
    }
  }
  const wide = count > 65535 ? Uint32Array : Uint16Array;
  const indices = new wide(nu * nv * 6);
  for (let j = 0, q = 0; j < nv; j++) {
    for (let i = 0; i < nu; i++, q += 6) {
      const a = j * (nu + 1) + i;
      const c = a + nu + 1;
      indices.set([a, c + 1, a + 1, a, c, c + 1], q);
    }
  }
  return { positions, normals, uvs, indices, count };
}

function range(positions) {
  const [min, max] = [Array(3).fill(Infinity), Array(3).fill(-Infinity)];
  for (let i = 0; i < positions.length; i++) {
    min[i % 3] = Math.min(min[i % 3], positions[i]);
    max[i % 3] = Math.max(max[i % 3], positions[i]);
  }
  return { min, max };
}

const attributesOf = (m, g) => ({
  POSITION: m.numbers(g.positions, "VEC3", range(g.positions)),
  NORMAL: m.numbers(g.normals, "VEC3"),
  TEXCOORD_0: m.numbers(g.uvs, "VEC2"),
});
const primitiveOf = (m, g, more) => ({
  attributes: attributesOf(m, g),
  indices: m.numbers(g.indices, "SCALAR"),
  ...more,
});
const plain = (i = 0) => ({
  pbrMetallicRoughness: {
    baseColorFactor: [0.3 + 0.6 * ((i * 0.37) % 1), 0.3 + 0.6 * ((i * 0.61) % 1), 0.5, 1],
    metallicFactor: 0,
    roughnessFactor: 0.3 + 0.6 * ((i * 0.23) % 1),
  },
});
const all = (list) => ({ scenes: [{ nodes: list.map((_, i) => i) }], nodes: list });
/** Places in a cube, `away` from each other */
function grid(count, away) {
  const side = Math.ceil(Math.cbrt(count));
  const at = (i) => (i - (side - 1) / 2) * away;
  return Array.from({ length: count }, (_, i) => [
    at(i % side),
    at(Math.floor(i / side) % side),
    at(Math.floor(i / side / side)),
  ]);
}

function surface(triangles) {
  const m = new Model();
  const primitives = [primitiveOf(m, ring(triangles), { material: 0 })];
  return m.glb({ ...all([{ mesh: 0 }]), meshes: [{ primitives }], materials: [plain()] });
}

/** Many small shapes, as of a machine or a building. With `copies`, all nodes show the same one. */
function parts(count, copies) {
  const m = new Model();
  const nodes = grid(count, 3).map((translation, i) => ({ mesh: copies ? 0 : i, translation }));
  const meshes = Array.from({ length: copies ? 1 : count }, (_, i) => ({
    primitives: [primitiveOf(m, ring(copies ? 400 : 150 + (i % 7) * 20), { material: i % 40 })],
  }));
  return m.glb({
    ...all(nodes),
    meshes,
    materials: Array.from({ length: 40 }, (_, i) => plain(i)),
  });
}

/** Every part names the vertices of the whole model, and uses a few of them. */
function sharedVertices(count, triangles) {
  const m = new Model();
  const g = ring(triangles);
  const attributes = attributesOf(m, g);
  const view = m.view(m.bytes(g.indices));
  const each = Math.floor(g.indices.length / 3 / count) * 3;
  const meshes = Array.from({ length: count }, (_, i) => ({
    primitives: [
      {
        attributes,
        indices: m.accessor(
          view,
          g.indices.subarray(i * each, i * each + each),
          "SCALAR",
          i && { byteOffset: i * each * g.indices.BYTES_PER_ELEMENT },
        ),
        material: 0,
      },
    ],
  }));
  return m.glb({ ...all(meshes.map((_, mesh) => ({ mesh }))), meshes, materials: [plain()] });
}

/** Some bodies with bones, all of them moving */
function bones(bodies, joints, triangles) {
  const m = new Model();
  const g = ring(triangles);
  const [at, weights] = [new Uint8Array(g.count * 4), new Float32Array(g.count * 4)];
  for (let i = 0; i < g.count; i++) {
    const turn = Math.atan2(g.positions[i * 3 + 2], g.positions[i * 3]) / TAU + 1;
    const place = (turn % 1) * joints;
    const first = Math.floor(place) % joints;
    at.set([first, (first + 1) % joints, 0, 0], i * 4);
    weights.set([1 - (place % 1), place % 1, 0, 0], i * 4);
  }
  const attributes = {
    ...attributesOf(m, g),
    JOINTS_0: m.numbers(at, "VEC4"),
    WEIGHTS_0: m.numbers(weights, "VEC4"),
  };
  const primitives = [{ attributes, indices: m.numbers(g.indices, "SCALAR"), material: 0 }];
  const keys = 300;
  const input = m.numbers(
    Float32Array.from({ length: keys }, (_, i) => i / 30),
    "SCALAR",
    { min: [0], max: [(keys - 1) / 30] },
  );
  const still = Float32Array.from({ length: joints * 16 }, (_, i) => +((i % 16) % 5 === 0));
  const inverseBindMatrices = m.numbers(still, "MAT4");
  const [nodes, skins, channels, samplers] = [[], [], [], []];
  const roots = [];
  for (const [b, translation] of grid(bodies, 3).entries()) {
    const root = nodes.push({ translation, children: [] }) - 1;
    roots.push(root);
    const first = nodes.length;
    for (let j = 0; j < joints; j++) {
      const node = nodes.push({}) - 1;
      nodes[root].children.push(node);
      const turn = (k) => 0.15 * Math.sin((k / keys) * TAU + j * 0.3 + b);
      const rotation = new Float32Array(keys * 4);
      const moved = new Float32Array(keys * 3);
      for (let k = 0; k < keys; k++) {
        rotation.set([0, 0, Math.sin(turn(k) / 2), Math.cos(turn(k) / 2)], k * 4);
        moved.set([0, turn(k), 0], k * 3);
      }
      for (const [path, data, type] of [
        ["rotation", rotation, "VEC4"],
        ["translation", moved, "VEC3"],
      ]) {
        const sampler = samplers.push({ input, output: m.numbers(data, type) }) - 1;
        channels.push({ sampler, target: { node, path } });
      }
    }
    const skin =
      skins.push({
        joints: Array.from({ length: joints }, (_, j) => first + j),
        inverseBindMatrices,
      }) - 1;
    roots.push(nodes.push({ mesh: 0, skin }) - 1);
  }
  return m.glb({
    ...{ scenes: [{ nodes: roots }], nodes, skins },
    ...{ meshes: [{ primitives }], materials: [plain()] },
    animations: [{ name: "wave", channels, samplers }],
  });
}

/** A face with as many expressions as a phone tracks. Each moves a part of it. */
function face(triangles, targets) {
  const m = new Model();
  const g = ring(triangles);
  const shapes = Array.from({ length: targets }, (_, t) => {
    const [moved, normals] = [new Float32Array(g.count * 3), new Float32Array(g.count * 3)];
    for (let i = 0; i < g.count; i++) {
      const turn = (Math.atan2(g.positions[i * 3 + 2], g.positions[i * 3]) / TAU + 1) % 1;
      const near = 1 - Math.abs(turn - (t + 0.5) / targets) * 5;
      if (near > 0) moved[i * 3 + 1] = near * 0.2;
      if (near > 0) normals[i * 3] = near * 0.1;
    }
    return {
      POSITION: m.numbers(moved, "VEC3", range(moved)),
      NORMAL: m.numbers(normals, "VEC3"),
    };
  });
  const keys = 60;
  const weights = new Float32Array(keys * targets);
  for (let i = 0; i < weights.length; i++)
    weights[i] = 0.5 + 0.5 * Math.sin((Math.floor(i / targets) / keys) * TAU + (i % targets));
  const input = m.numbers(
    Float32Array.from({ length: keys }, (_, i) => i / 30),
    "SCALAR",
    { min: [0], max: [(keys - 1) / 30] },
  );
  return m.glb({
    ...all([{ mesh: 0 }]),
    meshes: [
      {
        primitives: [primitiveOf(m, g, { material: 0, targets: shapes })],
        weights: Array(targets).fill(0),
      },
    ],
    materials: [plain()],
    animations: [
      {
        name: "talk",
        channels: [{ sampler: 0, target: { node: 0, path: "weights" } }],
        samplers: [{ input, output: m.numbers(weights, "SCALAR") }],
      },
    ],
  });
}

const embed = (m, bytes) => ({ bufferView: m.view(m.bytes(bytes)), mimeType: "image/png" });

/** Rings with a large image each */
function images(count, size) {
  const m = new Model();
  const g = ring(2000);
  const primitive = primitiveOf(m, g);
  const pictures = Array.from({ length: count }, (_, n) =>
    embed(
      m,
      png(size, (u, v) => {
        const w = 0.5 + 0.5 * Math.sin((u * (n + 2) + v) * TAU * 4);
        return [w, (((u * 64) | 0) + ((v * 64) | 0)) % 2 ? 0.3 : 0.7, n / count];
      }),
    ),
  );
  return m.glb({
    ...all(grid(count, 3).map((translation, mesh) => ({ mesh, translation }))),
    meshes: pictures.map((_, material) => ({ primitives: [{ ...primitive, material }] })),
    materials: pictures.map((_, index) => ({
      pbrMetallicRoughness: { baseColorTexture: { index }, metallicFactor: 0 },
    })),
    textures: pictures.map((_, source) => ({ source })),
    images: pictures,
  });
}

/** One ring for every mix of five things that a material can have: each needs a shader of its own. */
function materials() {
  const m = new Model();
  const primitive = primitiveOf(m, ring(2000));
  const image = embed(
    m,
    png(64, (u, v) => [0.5, 0.5, u > v ? 1 : 0.9]),
  );
  const index = 0;
  const made = Array.from({ length: 32 }, (_, i) => ({
    pbrMetallicRoughness: {
      metallicFactor: i & 1 ? 1 : 0,
      roughnessFactor: 0.5,
      ...(i & 2 && { baseColorTexture: { index } }),
      ...(i & 4 && { metallicRoughnessTexture: { index } }),
    },
    ...(i & 8 && { normalTexture: { index } }),
    ...(i & 16 && { doubleSided: true }),
  }));
  return m.glb({
    ...all(grid(made.length, 3).map((translation, mesh) => ({ mesh, translation }))),
    meshes: made.map((_, material) => ({ primitives: [{ ...primitive, material }] })),
    ...{ materials: made, textures: [{ source: 0 }], images: [image] },
  });
}

let codec;
async function draco(count, triangles) {
  codec ??= await draco3d.createEncoderModule();
  const m = new Model();
  const extension = "KHR_draco_mesh_compression";
  const meshes = Array.from({ length: count }, (_, i) => {
    const g = ring(triangles + (i % 5) * 2);
    const [builder, encoder, mesh] = [
      new codec.MeshBuilder(),
      new codec.Encoder(),
      new codec.Mesh(),
    ];
    builder.AddFacesToMesh(mesh, g.indices.length / 3, new Uint32Array(g.indices));
    const add = (kind, n, data) => builder.AddFloatAttributeToMesh(mesh, kind, g.count, n, data);
    const attributes = {
      POSITION: add(codec.POSITION, 3, g.positions),
      NORMAL: add(codec.NORMAL, 3, g.normals),
      TEXCOORD_0: add(codec.TEX_COORD, 2, g.uvs),
    };
    encoder.SetEncodingMethod(codec.MESH_EDGEBREAKER_ENCODING);
    encoder.SetAttributeQuantization(codec.POSITION, 14);
    encoder.SetAttributeQuantization(codec.NORMAL, 10);
    encoder.SetAttributeQuantization(codec.TEX_COORD, 12);
    const buffer = new codec.DracoInt8Array();
    const length = encoder.EncodeMeshToDracoBuffer(mesh, buffer);
    const data = Int8Array.from({ length }, (_, k) => buffer.GetValue(k));
    for (const o of [buffer, mesh, encoder, builder]) codec.destroy(o);
    return {
      primitives: [
        {
          attributes: {
            POSITION: m.accessor(undefined, g.positions, "VEC3", range(g.positions)),
            NORMAL: m.accessor(undefined, g.normals, "VEC3"),
            TEXCOORD_0: m.accessor(undefined, g.uvs, "VEC2"),
          },
          indices: m.accessor(undefined, g.indices, "SCALAR"),
          extensions: { [extension]: { bufferView: m.view(m.bytes(data)), attributes } },
          material: 0,
        },
      ],
    };
  });
  return m.glb({
    ...all(grid(count, 3).map((translation, mesh) => ({ mesh, translation }))),
    ...{ meshes, materials: [plain()] },
    ...{ extensionsUsed: [extension], extensionsRequired: [extension] },
  });
}

async function meshopt(triangles) {
  await MeshoptEncoder.ready;
  const m = new Model();
  const g = ring(triangles);
  const extension = "EXT_meshopt_compression";
  let fallback = 0;
  const pack = (data, stride, mode) => {
    const count = data.byteLength / stride;
    const bytes = new Uint8Array(data.buffer, data.byteOffset, data.byteLength);
    const packed = MeshoptEncoder.encodeGltfBuffer(bytes, count, stride, mode);
    const view = {
      ...{ buffer: 1, byteOffset: fallback, byteLength: data.byteLength },
      ...(mode === "ATTRIBUTES" && { byteStride: stride }),
      extensions: {
        [extension]: { ...m.bytes(packed), byteStride: stride, count, mode, filter: "NONE" },
      },
    };
    fallback += data.byteLength;
    return m.view(view);
  };
  const attributes = {
    POSITION: m.accessor(
      pack(g.positions, 12, "ATTRIBUTES"),
      g.positions,
      "VEC3",
      range(g.positions),
    ),
    NORMAL: m.accessor(pack(g.normals, 12, "ATTRIBUTES"), g.normals, "VEC3"),
    TEXCOORD_0: m.accessor(pack(g.uvs, 8, "ATTRIBUTES"), g.uvs, "VEC2"),
  };
  const wide = new Uint32Array(g.indices);
  const indices = m.accessor(pack(wide, 4, "TRIANGLES"), wide, "SCALAR");
  return m.glb({
    ...all([{ mesh: 0 }]),
    meshes: [{ primitives: [{ attributes, indices, material: 0 }] }],
    materials: [plain()],
    buffers: [{ byteLength: fallback, extensions: { [extension]: { fallback: true } } }],
    ...{ extensionsUsed: [extension], extensionsRequired: [extension] },
  });
}

/** Everything in one text, as base64 */
function text(triangles) {
  const m = new Model();
  const primitives = [primitiveOf(m, ring(triangles), { material: 0 })];
  const uri = `data:application/octet-stream;base64,${m.data.toString("base64")}`;
  return Buffer.from(
    m.gltf({ ...all([{ mesh: 0 }]), meshes: [{ primitives }], materials: [plain()] }, uri),
  );
}

const round = (v) => Number(v.toFixed(5));
const rows = (data, n, line) =>
  Array.from({ length: data.length / n }, (_, i) =>
    line([...data.subarray(i * n, i * n + n)].map(round)),
  );

function obj(triangles) {
  const g = ring(triangles);
  const lines = [
    ...rows(g.positions, 3, (v) => `v ${v.join(" ")}`),
    ...rows(g.uvs, 2, (v) => `vt ${v.join(" ")}`),
    ...rows(g.normals, 3, (v) => `vn ${v.join(" ")}`),
    ...rows(
      g.indices,
      3,
      (f) =>
        `f ${f
          .map((i) =>
            Array(3)
              .fill(i + 1)
              .join("/"),
          )
          .join(" ")}`,
    ),
  ];
  return Buffer.from(`${lines.join("\n")}\n`);
}

function stl(triangles) {
  const g = ring(triangles);
  const count = g.indices.length / 3;
  const out = Buffer.alloc(84 + count * 50);
  out.writeUInt32LE(count, 80);
  for (let i = 0; i < count; i++) {
    for (let k = 0; k < 3; k++) {
      const v = g.indices[i * 3 + k] * 3;
      for (let a = 0; a < 3; a++) {
        out.writeFloatLE(g.positions[v + a], 84 + i * 50 + 12 + k * 12 + a * 4);
      }
    }
  }
  return out;
}

function ply(triangles) {
  const g = ring(triangles);
  const faces = g.indices.length / 3;
  const head = [
    ...["ply", "format binary_little_endian 1.0", `element vertex ${g.count}`],
    ...["x", "y", "z", "nx", "ny", "nz"].map((n) => `property float ${n}`),
    ...[`element face ${faces}`, "property list uchar int vertex_indices", "end_header", ""],
  ].join("\n");
  const [points, sides] = [Buffer.alloc(g.count * 24), Buffer.alloc(faces * 13)];
  for (let i = 0; i < g.count * 3; i++) {
    const at = Math.floor(i / 3) * 24 + (i % 3) * 4;
    points.writeFloatLE(g.positions[i], at);
    points.writeFloatLE(g.normals[i], at + 12);
  }
  for (let i = 0; i < faces; i++) {
    sides[i * 13] = 3;
    for (let k = 0; k < 3; k++) sides.writeInt32LE(g.indices[i * 3 + k], i * 13 + 1 + k * 4);
  }
  return Buffer.concat([Buffer.from(head), points, sides]);
}

function dae(triangles) {
  const g = ring(triangles);
  const source = (id, data, n, names) => `<source id="${id}">
<float_array id="${id}-a" count="${data.length}">${Array.from(data, round).join(" ")}</float_array>
<technique_common><accessor source="#${id}-a" count="${data.length / n}" stride="${n}">${names
    .map((name) => `<param name="${name}" type="float"/>`)
    .join("")}</accessor></technique_common></source>`;
  const sides = Array.from(g.indices, (i) => `${i} ${i}`).join(" ");
  return Buffer.from(`<?xml version="1.0" encoding="utf-8"?>
<COLLADA xmlns="http://www.collada.org/2005/11/COLLADASchema" version="1.4.1">
<asset><unit name="meter" meter="1"/><up_axis>Y_UP</up_axis></asset>
<library_geometries><geometry id="g"><mesh>
${source("p", g.positions, 3, ["X", "Y", "Z"])}
${source("n", g.normals, 3, ["X", "Y", "Z"])}
<vertices id="v"><input semantic="POSITION" source="#p"/></vertices>
<triangles count="${g.indices.length / 3}"><input semantic="VERTEX" source="#v" offset="0"/>
<input semantic="NORMAL" source="#n" offset="1"/><p>${sides}</p></triangles>
</mesh></geometry></library_geometries>
<library_visual_scenes><visual_scene id="s"><node id="o"><instance_geometry url="#g"/></node>
</visual_scene></library_visual_scenes>
<scene><instance_visual_scene url="#s"/></scene></COLLADA>`);
}

function usda(triangles) {
  const g = ring(triangles);
  const three = (data) => rows(data, 3, (v) => `(${v.join(", ")})`).join(", ");
  return Buffer.from(`#usda 1.0
(
    defaultPrim = "ring"
    metersPerUnit = 1
    upAxis = "Y"
)
def Mesh "ring"
{
    int[] faceVertexCounts = [${Array(g.indices.length / 3)
      .fill(3)
      .join(", ")}]
    int[] faceVertexIndices = [${g.indices.join(", ")}]
    normal3f[] normals = [${three(g.normals)}] (
        interpolation = "vertex"
    )
    point3f[] points = [${three(g.positions)}]
    uniform token subdivisionScheme = "none"
}
`);
}

function crc(data) {
  let c = ~0;
  for (const b of data) {
    c ^= b;
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
  }
  return ~c >>> 0;
}
function zip(files) {
  const [out, list] = [[], []];
  let at = 0;
  for (const [name, data] of Object.entries(files)) {
    const packed = deflateRawSync(data);
    const common = Buffer.alloc(26);
    common.writeUInt16LE(20, 0);
    common.writeUInt16LE(8, 4);
    common.writeUInt32LE(crc(data), 10);
    common.writeUInt32LE(packed.length, 14);
    common.writeUInt32LE(data.length, 18);
    common.writeUInt16LE(name.length, 22);
    const head = Buffer.concat([Buffer.from("PK\x03\x04", "latin1"), common, Buffer.from(name)]);
    const rest = Buffer.alloc(14);
    rest.writeUInt32LE(at, 10);
    const start = Buffer.from("PK\x01\x02\x14\x00", "latin1");
    list.push(Buffer.concat([start, common, rest, Buffer.from(name)]));
    out.push(head, packed);
    at += head.length + packed.length;
  }
  const index = Buffer.concat(list);
  const end = Buffer.alloc(22);
  end.write("PK\x05\x06", "latin1");
  end.writeUInt16LE(list.length, 8);
  end.writeUInt16LE(list.length, 10);
  end.writeUInt32LE(index.length, 12);
  end.writeUInt32LE(at, 16);
  return Buffer.concat([...out, index, end]);
}

function threeMf(triangles) {
  const g = ring(triangles);
  const model = `<?xml version="1.0" encoding="UTF-8"?>
<model unit="meter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02"><resources>
<object id="1" type="model"><mesh><vertices>
${rows(g.positions, 3, ([x, y, z]) => `<vertex x="${x}" y="${y}" z="${z}"/>`).join("\n")}
</vertices><triangles>
${rows(g.indices, 3, ([a, b, c]) => `<triangle v1="${a}" v2="${b}" v3="${c}"/>`).join("\n")}
</triangles></mesh></object></resources><build><item objectid="1"/></build></model>`;
  const types = "http://schemas.openxmlformats.org/package/2006";
  return zip({
    "[Content_Types].xml": Buffer.from(
      `<?xml version="1.0" encoding="UTF-8"?><Types xmlns="${types}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="model" ContentType="application/vnd.ms-package.3dmanufacturing-3dmodel+xml"/></Types>`,
    ),
    "_rels/.rels": Buffer.from(
      `<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="${types}/relationships"><Relationship Target="/3D/3dmodel.model" Id="r" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/></Relationships>`,
    ),
    "3D/3dmodel.model": Buffer.from(model),
  });
}

/** Only what a reader needs: one shape on one node */
function fbx(triangles) {
  const g = ring(triangles);
  const number = (n) => {
    const b = Buffer.alloc(5);
    b.write("I", "latin1");
    b.writeInt32LE(n, 1);
    return b;
  };
  const id = (n) => {
    const b = Buffer.alloc(9);
    b.write("L", "latin1");
    b.writeBigInt64LE(BigInt(n), 1);
    return b;
  };
  const string = (s) => {
    const b = Buffer.alloc(5 + s.length);
    b.write("S", "latin1");
    b.writeUInt32LE(s.length, 1);
    b.write(s, 5, "latin1");
    return b;
  };
  const array = (kind, data) => {
    const b = Buffer.alloc(13);
    b.write(kind, "latin1");
    b.writeUInt32LE(data.length, 1);
    b.writeUInt32LE(0, 5);
    b.writeUInt32LE(data.byteLength, 9);
    return Buffer.concat([b, Buffer.from(data.buffer)]);
  };
  const node = (name, values = [], inside = []) => ({ name, values, inside });
  const write = ({ name, values, inside }, at) => {
    const own = Buffer.concat(values);
    const parts = [own];
    let end = at + 13 + name.length + own.length;
    for (const child of inside) {
      const made = write(child, end);
      parts.push(made);
      end += made.length;
    }
    if (inside.length) parts.push(Buffer.alloc(13));
    if (inside.length) end += 13;
    const head = Buffer.alloc(13);
    head.writeUInt32LE(end, 0);
    head.writeUInt32LE(values.length, 4);
    head.writeUInt32LE(own.length, 8);
    head.writeUInt8(name.length, 12);
    return Buffer.concat([head, Buffer.from(name), ...parts]);
  };
  const corners = Int32Array.from(g.indices, (v, i) => (i % 3 === 2 ? ~v : v));
  const layer = node(
    "LayerElementNormal",
    [number(0)],
    [
      node("Version", [number(101)]),
      node("Name", [string("")]),
      node("MappingInformationType", [string("ByVertice")]),
      node("ReferenceInformationType", [string("Direct")]),
      node("Normals", [array("d", Float64Array.from(g.normals))]),
    ],
  );
  const shape = node(
    "Geometry",
    [id(100), string("ring\x00\x01Geometry"), string("Mesh")],
    [
      node("Vertices", [array("d", Float64Array.from(g.positions))]),
      node("PolygonVertexIndex", [array("i", corners)]),
      layer,
      node(
        "Layer",
        [number(0)],
        [
          node(
            "LayerElement",
            [],
            [node("Type", [string("LayerElementNormal")]), node("TypedIndex", [number(0)])],
          ),
        ],
      ),
    ],
  );
  const top = [
    node("FBXHeaderExtension", [], [node("FBXVersion", [number(7400)])]),
    node(
      "Objects",
      [],
      [
        shape,
        node(
          "Model",
          [id(200), string("ring\x00\x01Model"), string("Mesh")],
          [node("Version", [number(232)])],
        ),
      ],
    ),
    node(
      "Connections",
      [],
      [node("C", [string("OO"), id(100), id(200)]), node("C", [string("OO"), id(200), id(0)])],
    ),
  ];
  const head = Buffer.alloc(27);
  head.write("Kaydara FBX Binary  \x00\x1a\x00", "latin1");
  head.writeUInt32LE(7400, 23);
  const out = [head];
  let at = 27;
  for (const n of top) {
    const made = write(n, at);
    out.push(made);
    at += made.length;
  }
  return Buffer.concat([...out, Buffer.alloc(13 + 200)]);
}

function capture(count) {
  let seed = 1;
  const random = () => {
    seed = (seed * 48271) % 2147483647;
    return seed / 2147483647;
  };
  const list = Array.from({ length: count }, () => {
    const [a, b] = [random() * TAU, random() * TAU];
    const out = 1 + 0.3 * Math.cos(b);
    return {
      place: [out * Math.cos(a), 0.3 * Math.sin(b), out * Math.sin(a)],
      turn: [0, Math.sin(a / 2), 0, Math.cos(a / 2)],
      size: [0.004, 0.004, 0.001],
      color: [random(), 0.5, 0.5],
      opacity: 0.9,
      shine: [],
    };
  });
  return splats.splat(list);
}

const M = 1_000_000;
/** By name. With `more`, there is a second one with four times as much. */
export const MODELS = {
  small: { what: "a shape of 2,000 triangles", file: "glb", make: () => surface(2000) },
  surface: {
    what: "one shape of 1M triangles",
    more: "4M",
    file: "glb",
    make: (n) => surface(M * n),
  },
  parts: {
    what: "2,000 parts with 40 materials",
    more: "8,000",
    file: "glb",
    make: (n) => parts(2000 * n),
  },
  copies: {
    what: "2,000 nodes that show the same shape",
    more: "8,000",
    file: "glb",
    make: (n) => parts(2000 * n, true),
  },
  shared: {
    what: "200 parts that name the vertices of a whole of 400,000 triangles",
    more: "800",
    file: "glb",
    make: (n) => sharedVertices(200 * n, 400_000),
  },
  bones: {
    what: "10 bodies with 100 bones and 20,000 triangles each, moving",
    more: "40",
    file: "glb",
    make: (n) => bones(10 * n, 100, 20_000),
  },
  face: {
    what: "a face of 40,000 triangles with 52 expressions, moving",
    more: "160,000",
    file: "glb",
    make: (n) => face(40_000 * n, 52),
  },
  images: { what: "12 images of 2048 × 2048", file: "glb", make: () => images(12, 2048) },
  // Mostly the time for the shaders, so they are new each time
  materials: { what: "32 kinds of material", file: "glb", cold: true, make: () => materials() },
  draco: {
    what: "Draco, 1M triangles in one part",
    file: "glb",
    make: () => draco(1, M),
  },
  "draco-parts": {
    what: "Draco, 500 parts of 1,000 triangles",
    more: "2,000",
    file: "glb",
    make: (n) => draco(500 * n, 1000),
  },
  meshopt: { what: "meshopt, 1M triangles", file: "glb", make: () => meshopt(M) },
  text: {
    what: "a .gltf with its data as base64, 1M triangles",
    file: "gltf",
    make: () => text(M),
  },
  obj: {
    what: "OBJ, 250,000 triangles",
    more: "1M",
    file: "obj",
    make: (n) => obj((M / 4) * n),
  },
  stl: { what: "STL, 250,000 triangles", more: "1M", file: "stl", make: (n) => stl((M / 4) * n) },
  ply: { what: "PLY, 250,000 triangles", more: "1M", file: "ply", make: (n) => ply((M / 4) * n) },
  fbx: { what: "FBX, 250,000 triangles", more: "1M", file: "fbx", make: (n) => fbx((M / 4) * n) },
  dae: { what: "DAE, 100,000 triangles", more: "400,000", file: "dae", make: (n) => dae(1e5 * n) },
  "3mf": {
    what: "3MF, 100,000 triangles",
    more: "400,000",
    file: "3mf",
    make: (n) => threeMf(1e5 * n),
  },
  usd: {
    what: "USDA, 100,000 triangles",
    more: "400,000",
    file: "usda",
    make: (n) => usda(1e5 * n),
  },
  splats: {
    what: "250,000 Gaussian splats",
    // It draws them with WebGPU only.
    three: false,
    more: "1M",
    file: "splat",
    make: (n) => capture((M / 4) * n),
  },
};
