import { readFileSync } from "node:fs";
import { join } from "node:path";
// @ts-expect-error: it comes without types
import { validateBytes } from "gltf-validator";
import { expect, test } from "vitest";
import type { Kept } from "../files.ts";
import { Document, type Edits, NOTHING } from "./document.ts";
import { type Motion, STILL, turn } from "./math.ts";

const fixtures = join(import.meta.dirname, "../../../../fixtures");
const disk = (name: string) => new Uint8Array(readFileSync(join(fixtures, name)));
/** The files next to `name`, or the ones in `files` */
const open = (
  name: string,
  files?: Record<string, Uint8Array | string>,
  elsewhere: string[] = [],
) =>
  Document.open({
    name,
    notes: new Map(elsewhere.map((n) => [n, "elsewhere"])),
    async read(file = name) {
      if (!files) return disk(join(name, "..", file === name ? name.replace(/.*\//, "") : file));
      const data = files[file];
      return typeof data === "string" ? new TextEncoder().encode(data) : data;
    },
  } as Kept);

const bytesOf = async (blob: Blob) => new Uint8Array(await blob.arrayBuffer());
/** The JSON and the other chunk of a GLB */
function split(glb: Uint8Array) {
  const view = new DataView(glb.buffer, glb.byteOffset);
  const end = 20 + view.getUint32(12, true);
  expect(view.getUint32(8, true)).toBe(glb.length);
  return {
    json: JSON.parse(new TextDecoder().decode(glb.subarray(20, end))),
    bin: glb.subarray(end + 8),
  };
}
const saved = async (file: Document, moves: Edits["moves"] = new Map()) =>
  split(await bytesOf(file.save({ ...NOTHING, moves })));
const node = (file: Document, name: string) => {
  const i = file.json.nodes.findIndex((n: { name?: string }) => n.name === name);
  expect(i).toBeGreaterThanOrEqual(0);
  return i;
};
const right: Motion = { ...STILL, move: [1, 0, 0] };

const GLBS = [
  ...["chair", "bones", "moves", "tube", "bracket", "balls", "quad", "webp", "ktx2", "draco"],
  ...["meshopt", "sparse", "old-material"],
].map((n) => `${n}.glb`);

test.each(GLBS)("without a change, %s keeps everything", async (name) => {
  const [before, after] = [split(disk(name)), await saved(await open(name))];
  expect(after.json).toEqual(before.json);
  expect(Buffer.compare(after.bin, before.bin)).toBe(0);
});

test("changes only the nodes that were moved", async () => {
  const file = await open("chair.glb");
  const [seat, lamp] = [node(file, "Seat"), node(file, "Lamp")];
  const m = { move: [1, 2, 3], turn: turn([0, 1, 0], Math.PI / 2), scale: 2 } as const;
  const [before, after] = [
    split(disk("chair.glb")),
    await saved(
      file,
      new Map([
        [seat, m],
        [lamp, right],
      ]),
    ),
  ];
  const { translation, rotation, scale, ...rest } = after.json.nodes[seat];
  expect(translation).toEqual([1, 3, 3]);
  expect(rotation).toEqual([0, 1, 0, 1].map((v) => Number((v * Math.SQRT1_2).toPrecision(9))));
  expect(scale).toEqual([2, 0.24, 2]);
  expect(rest.extensions).toEqual({ EXAMPLE_note: { text: "nobody knows this" } });
  // What has a matrix keeps one.
  expect(Object.keys(after.json.nodes[lamp])).toEqual(["name", "mesh", "matrix"]);
  expect(after.json.nodes[lamp].matrix[12]).toBeCloseTo(-0.2);
  for (const i of [seat, lamp]) after.json.nodes[i] = before.json.nodes[i];
  expect(after.json).toEqual(before.json);
  expect(after.json.extras).toEqual({ shop: "miru3d" });
  expect(Buffer.compare(after.bin, before.bin)).toBe(0);
});

test("puts a node around one that an animation moves", async () => {
  const file = await open("moves.glb");
  const { json } = await saved(file, new Map([[1, right]]));
  const before = split(disk("moves.glb")).json;
  expect(json.nodes.slice(0, 5)).toEqual(before.nodes);
  expect(json.nodes.slice(5)).toEqual([
    {
      name: "node.moved",
      children: [1],
      ...{ translation: [1, 0, 0], rotation: [0, 0, 0, 1] },
      scale: [1, 1, 1],
    },
  ]);
  expect(json.scenes).toEqual([{ nodes: [0, 5, 2, 3, 4] }]);
  expect(json.animations).toEqual(before.animations);
  // Morph weights do not say where a node is.
  const { json: morphed } = await saved(file, new Map([[4, right]]));
  expect(morphed.nodes).toHaveLength(5);
  expect(morphed.nodes[4].translation).toEqual([5, 0, 0]);
});

test("knows an animation through a pointer", async () => {
  const pointer = "/nodes/0/translation";
  const target = { path: "pointer", extensions: { KHR_animation_pointer: { pointer } } };
  const json = {
    nodes: [{ name: "a", mesh: 0 }],
    meshes: [{}],
    animations: [{ channels: [{ sampler: 0, target }] }],
  };
  const file = await open("a.gltf", { "a.gltf": JSON.stringify(json) });
  const { json: after } = await saved(file, new Map([[0, right]]));
  expect(after.nodes[1]).toMatchObject({ name: "a.moved", children: [0] });
});

test("finds what moves a part", async () => {
  const bones = await open("bones.glb");
  expect(bones.movable(node(bones, "box"))).toEqual([node(bones, "lower")]);
  expect(bones.movable(node(bones, "Armature"))).toEqual([node(bones, "Armature")]);
  const chair = await open("chair.glb");
  expect(chair.movable(node(chair, "Chair"))).toEqual([node(chair, "Chair")]);
  // Only what is in the scene is a part.
  expect(chair.shapes).not.toContain(node(chair, "elsewhere"));
  expect(chair.shapes).toHaveLength(9);
});

test("puts the files of a .gltf into one GLB", async () => {
  const { json, bin } = await saved(await open("outside/outside.gltf"));
  expect(json.buffers).toEqual([{ byteLength: bin.length }]);
  const [image] = json.images;
  expect(image).toMatchObject({ name: "four colors.png", mimeType: "image/png" });
  expect(image.uri).toBeUndefined();
  const view = json.bufferViews[image.bufferView];
  const data = bin.subarray(view.byteOffset, view.byteOffset + view.byteLength);
  expect(Buffer.compare(data, disk("outside/images/four colors.png"))).toBe(0);
  expect(Buffer.compare(bin.subarray(0, 140), disk("outside/outside.bin"))).toBe(0);
  const { json: data64 } = await saved(await open("data.gltf"));
  expect(data64.images[0]).toEqual({ mimeType: "image/png", bufferView: expect.any(Number) });
});

test("leaves out nothing that was missing", async () => {
  const json = {
    buffers: [
      { uri: "gone.bin", byteLength: 4 },
      { uri: "b%20c.bin", byteLength: 3 },
    ],
    bufferViews: [
      { buffer: 0, byteLength: 4 },
      { buffer: 1, byteOffset: 1, byteLength: 2 },
    ],
    images: [{ uri: "gone.png" }, { uri: "data:image/png,%01%02" }, { uri: "old.TGA" }],
  };
  const file = await open("a.gltf", {
    "a.gltf": JSON.stringify(json),
    "b c.bin": new Uint8Array([7, 8, 9]),
    "old.TGA": new Uint8Array([5]),
  });
  const { json: after, bin } = await saved(file);
  expect(after.buffers).toEqual([{ byteLength: 12 }, { uri: "gone.bin", byteLength: 4 }]);
  expect(after.bufferViews.slice(0, 2)).toEqual([
    { buffer: 1, byteLength: 4 },
    { buffer: 0, byteOffset: 1, byteLength: 2 },
  ]);
  expect(after.images).toEqual([
    { uri: "gone.png" },
    { mimeType: "image/png", bufferView: 2 },
    { name: "old.TGA", mimeType: "image/x-tga", bufferView: 3 },
  ]);
  expect([...bin]).toEqual([7, 8, 9, 0, 1, 2, 0, 0, 5, 0, 0, 0]);
});

test("opens JSON with small mistakes, and no other", async () => {
  const text = '{"nodes":[{"name":"two\nlines"}]}\0\0';
  expect((await open("a.gltf", { "a.gltf": text })).name(0)).toBe("two lines");
  const broken = open("a.gltf", { "a.gltf": "{" });
  await expect(broken).rejects.toThrow(
    expect.objectContaining({ name: "EditError", code: "broken" }),
  );
});

test.each([
  ["a child by its name", { nodes: [{ mesh: 0, children: ["0"] }] }],
  ["a child that does not exist", { nodes: [{ children: [1] }] }],
  ["a node of the scene that does not exist", { nodes: [{}], scenes: [{ nodes: [0, 99] }] }],
  ["a bone that does not exist", { nodes: [{}], skins: [{ joints: [1] }] }],
  ["two parents", { nodes: [{ children: [2] }, { children: [2] }, {}] }],
  ["a loop", { nodes: [{}, { children: [2] }, { children: [1] }] }],
  [
    "an animation of nothing",
    { nodes: [{}], animations: [{ channels: [{ target: { node: 1, path: "scale" } }] }] },
  ],
])("does not edit a file with %s", (_, json) => {
  expect(() => new Document(json)).toThrow(expect.objectContaining({ code: "broken" }));
});

test("moves nothing twice when the scene names a node again", () => {
  const nodes = [{ children: [1] }, { mesh: 0 }, { mesh: 0 }];
  expect(new Document({ nodes, scenes: [{ nodes: [0, 1, 2, 2] }] }).roots).toEqual([0, 2]);
});

test("many children and long rows of bones take no time", () => {
  const count = 200_000;
  const wide = { nodes: [{ children: Array.from({ length: count }, (_, i) => i + 1) }] };
  const nodes = [...wide.nodes, ...Array.from({ length: count }, () => ({ mesh: 0 }))];
  expect(new Document({ nodes }).shapes).toHaveLength(count);
  const joints = Array.from({ length: count }, (_, i) => i);
  const row = joints.map((i) => (i + 1 < count ? { children: [i + 1] } : {}));
  const file = new Document({ nodes: [...row, { mesh: 0, skin: 0 }], skins: [{ joints }] });
  expect(file.movable(count)).toEqual([0]);
});

test("a rotation of zeros is none, and keeps the turn of a move", async () => {
  const file = new Document({ nodes: [{ mesh: 0, rotation: [0, 0, 0, 0] }] });
  const { json } = await saved(file, new Map([[0, { ...STILL, turn: turn([0, 1, 0], Math.PI) }]]));
  expect(json.nodes[0].rotation[1]).toBeCloseTo(1);
});

test("refuses a GLB of more than 4 GB", async () => {
  const large = { length: 2 ** 32, byteLength: 2 ** 32 } as Uint8Array<ArrayBuffer>;
  const file = new Document({ asset: { version: "2.0" } }, large);
  expect(() => file.save(NOTHING)).toThrow(expect.objectContaining({ code: "too-large" }));
});

test("an image that was found by its name only is saved when a surface has it", async () => {
  const image = (name: string) => ({ uri: `C:/art/${name}.png` });
  const png = disk("outside/images/four colors.png");
  const gltf = (over: object) =>
    JSON.stringify({
      asset: { version: "2.0" },
      images: ["seen", "private", "hidden", "beside"].map(image),
      textures: [0, 1, 2].map((source) => ({ source })),
      materials: [
        { normalTexture: { index: 0 } },
        { pbrMetallicRoughness: { baseColorTexture: { index: 2 } } },
      ],
      // Nothing has the second shape.
      meshes: [0, 1].map((material) => ({ primitives: [{ attributes: {}, material }] })),
      nodes: [{ mesh: 0 }],
      scenes: [{ nodes: [0] }],
      ...over,
    });
  const files = (over = {}) => ({
    "a.gltf": gltf(over),
    ...Object.fromEntries(
      ["seen", "private", "hidden", "beside"].map((n) => [`C:/art/${n}.png`, png]),
    ),
  });
  const by = ["seen", "private", "hidden"].map((n) => `C:/art/${n}.png`);
  const file = await open("a.gltf", files(), by);
  expect(file.leftOut).toEqual(["C:/art/private.png", "C:/art/hidden.png"]);
  const { json } = await saved(file);
  expect(json.images.map((i: { uri?: string }) => i.uri)).toEqual([
    undefined,
    "C:/art/private.png",
    "C:/art/hidden.png",
    undefined,
  ]);
  expect(json.buffers[0].byteLength).toBe(2 * Math.ceil(png.length / 4) * 4);
  // A shape that only another scene shows counts as well.
  const more = { nodes: [{ mesh: 0 }, { mesh: 1 }] };
  expect((await open("a.gltf", files(more), by)).leftOut).toEqual(["C:/art/private.png"]);
  expect((await open("a.gltf", files())).leftOut).toEqual([]);
  // The same file as one that is used
  const images = ["seen", "seen", "hidden"].map(image);
  const both = await open("a.gltf", files({ images }), by);
  expect(both.leftOut).toEqual(["C:/art/hidden.png"]);
});

test.each([...GLBS, "data.gltf", "outside/outside.gltf"])(
  "adds no mistakes to %s",
  async (name) => {
    const kinds = async (data: Uint8Array) => {
      const { issues } = await validateBytes(data, {
        maxIssues: 0,
        externalResourceFunction: async (uri: string) => disk(join(name, "..", decodeURI(uri))),
      });
      const errors = issues.messages.filter((m: { severity: number }) => m.severity === 0);
      return new Set(errors.map((m: { code: string }) => m.code));
    };
    const file = await open(name);
    const m = { move: [0.1, 0.2, 0.3], turn: turn([0, 0, 1], 0.3), scale: 1.5 } as const;
    const nodes = new Set([...file.roots, ...file.shapes].flatMap((n) => file.movable(n)));
    const moves = new Map([...nodes].map((n) => [n, m]));
    const after = await bytesOf(file.save({ ...NOTHING, moves }));
    const before = await kinds(disk(name));
    expect([...(await kinds(after))].filter((code) => !before.has(code))).toEqual([]);
  },
);
