// What a file has after parts were deleted and materials were changed.
import { readFileSync } from "node:fs";
import { join } from "node:path";
// @ts-expect-error: it comes without types
import { validateBytes } from "gltf-validator";
import { describe, expect, test } from "vitest";
import { read, twice, write } from "../../../../tests/twice.ts";
import type { Kept } from "../files.ts";
import { Document, type Edits, NONE, NOTHING, type Paint } from "./document.ts";
import { change, type Look, lookOf } from "./look.ts";
import { STILL } from "./math.ts";

// biome-ignore lint/suspicious/noExplicitAny: the JSON of a file, with whatever is in it
type Json = any;

const fixtures = join(import.meta.dirname, "../../../../fixtures");
const disk = (name: string) => new Uint8Array(readFileSync(join(fixtures, name)));
const open = (data: Uint8Array) => Document.open({ name: "a.glb", read: async () => data } as Kept);
const save = async (file: Document, edits: Partial<Edits>) =>
  new Uint8Array(await file.save({ ...NOTHING, ...edits }).arrayBuffer());
const saved = async (file: Document, edits: Partial<Edits>) => read(await save(file, edits));
const remove = (...nodes: number[]) => ({ removed: new Set(nodes) });
const all = (material: number, look: Partial<Look>) => ({
  paints: new Map<number, Paint>([[material, { all: look, own: new Map() }]]),
});
const own = (material: number, look: Partial<Look>, ...nodes: number[]) => ({
  paints: new Map<number, Paint>([
    [material, { all: {}, own: new Map(nodes.map((n) => [n, look])) }],
  ]),
});

const ALONE = [
  ...["balls", "bones", "bracket", "draco", "ktx2", "meshopt", "moves", "old-material", "quad"],
  ...["sparse", "tube", "webp"],
].map((n) => `${n}.glb`);

/** The chair without the extension that nobody knows, so that numbers can change */
const plainChair = () => {
  const { json, bin } = read(disk("chair.glb"));
  delete json.extensionsUsed;
  delete json.extensions;
  for (const n of json.nodes) delete n.extensions;
  return { json, bin, data: write(json, bin) };
};
const find = (json: Json, name: string) => json.nodes.findIndex((n: Json) => n.name === name);

describe("a deleted part", () => {
  // "sparse.glb" has something that nothing uses, and that stays in the copy as well.
  test.each(ALONE.filter((n) => n !== "sparse.glb"))(
    "takes all with it that only it used: %s",
    async (name) => {
      const alone = read(disk(name));
      const file = await open(twice(disk(name), [1, 0, 0]));
      const last = file.json.nodes.length - 1;
      const { json, bin } = await saved(file, remove(last));
      expect(json).toEqual(alone.json);
      expect(Buffer.compare(bin, alone.bin)).toBe(0);
      // The numbers of the copy change when the first ones go.
      const roots = file.roots.filter((n) => n !== last);
      const rest = await saved(file, remove(...roots));
      expect(rest.bin.length).toBe(alone.bin.length);
      expect(Buffer.compare(rest.bin, alone.bin)).toBe(0);
      const { scenes, nodes, ...others } = rest.json;
      const { scenes: _, nodes: before, ...same } = alone.json;
      expect(others).toEqual(same);
      expect(nodes.slice(0, -1)).toEqual(before);
      expect(scenes[0].nodes).toEqual([before.length]);
    },
  );

  test("leaves what others use", async () => {
    const { json, bin, data } = plainChair();
    const file = await open(data);
    const [leg, lamp] = [find(json, "Leg 1"), find(json, "Lamp")];
    const one = await saved(file, remove(leg));
    expect(one.json.nodes).toHaveLength(json.nodes.length - 1);
    expect(find(one.json, "Leg 1")).toBe(-1);
    for (const kind of ["meshes", "materials", "accessors", "bufferViews", "buffers"]) {
      expect(one.json[kind]).toEqual(json[kind]);
    }
    expect(Buffer.compare(one.bin, bin)).toBe(0);
    // The parts after it are still where they were.
    const [chair] = one.json.nodes.filter((n: Json) => n.name === "Chair");
    const names = chair.children.map((n: number) => one.json.nodes[n].name);
    expect(names).toEqual(["Seat", "Back", "Leg 2", "Leg 3", "Leg 4"]);
    expect(one.json.nodes[one.json.scenes[1].nodes[0]].name).toBe("elsewhere");
    // Both of the parts with the third shape
    const both = await saved(file, remove(lamp, lamp + 1));
    expect(both.json.meshes).toEqual(json.meshes.slice(0, 2));
    expect(both.json.materials).toEqual(json.materials.slice(0, 2));
    expect(both.json.accessors).toEqual(json.accessors);
  });

  test("of a group takes the parts in it, also when some were deleted before", async () => {
    const { json, data } = plainChair();
    const [chair, seat] = [find(json, "Chair"), find(json, "Seat")];
    const { json: after } = await saved(await open(data), remove(seat, chair));
    expect(after.nodes.map((n: Json) => n.name)).toEqual([
      ...["Furniture", "Squeezed", "Crate", "Lamp", undefined, "elsewhere"],
    ]);
  });

  test("is cut out of data that has many shapes, and what nothing used stays", async () => {
    const accessor = (at: number, count: number, bufferView = 0) => ({
      ...{ bufferView, byteOffset: at, componentType: 5126, type: "VEC3", count },
    });
    const mesh = (i: number) => ({ primitives: [{ attributes: { POSITION: i } }] });
    const json = {
      asset: { version: "2.0" },
      scenes: [{ nodes: [0, 1, 2] }],
      nodes: [{ mesh: 0 }, { mesh: 1 }, { mesh: 2 }],
      // Nothing uses the last one, but it needs data that the second one has.
      meshes: [mesh(0), mesh(1), mesh(2), mesh(3)],
      accessors: [
        ...[accessor(0, 1), accessor(12, 2), accessor(40, 1)],
        { ...accessor(24, 1), name: "unused" },
        { ...accessor(0, 1, 1), name: "unused as well" },
      ],
      materials: [{ name: "unused" }],
      bufferViews: [
        { buffer: 0, byteLength: 52 },
        { buffer: 0, byteOffset: 52, byteLength: 12 },
      ],
      buffers: [{ byteLength: 64 }],
    };
    const bin = Uint8Array.from({ length: 64 }, (_, i) => i);
    const { json: after, bin: left } = await saved(await open(write(json, bin)), remove(1));
    // From 12 to 24: the rest of the second shape is also in the one that nothing uses. What is
    // from 36 to 40 belongs to nothing.
    expect([...left]).toEqual([...bin.subarray(0, 12), ...bin.subarray(24)]);
    expect(after.meshes).toEqual([mesh(0), mesh(1), mesh(2)]);
    expect(after.accessors.map((a: Json) => a.byteOffset)).toEqual([0, 28, 12, 0]);
    expect(after.bufferViews).toEqual([
      { buffer: 0, byteLength: 40 },
      { buffer: 0, byteOffset: 40, byteLength: 12 },
    ]);
    expect(after.buffers).toEqual([{ byteLength: 52 }]);
    expect(after.materials).toEqual(json.materials);
  });

  test("leaves whole rows of data where the numbers of a point are together", async () => {
    // Three points: 12 bytes for the place, and 8 for the place in an image that only one shape has
    const place = { bufferView: 0, componentType: 5126, count: 3, type: "VEC3" };
    const image = { ...place, byteOffset: 12, type: "VEC2" };
    const attributes = [{ POSITION: 0 }, { POSITION: 0, TEXCOORD_0: 1 }, { TEXCOORD_0: 1 }];
    const json = {
      asset: { version: "2.0" },
      nodes: [{ mesh: 0 }, { mesh: 1 }, { mesh: 2 }],
      meshes: attributes.map((a) => ({ primitives: [{ attributes: a }] })),
      accessors: [place, image],
      bufferViews: [{ buffer: 0, byteLength: 60, byteStride: 20 }],
      buffers: [{ byteLength: 60 }],
    };
    const file = await open(write(json, new Uint8Array(60)));
    for (const nodes of [
      [1, 2],
      [0, 1],
    ]) {
      const { json: after } = await saved(file, remove(...nodes));
      expect(after.accessors).toHaveLength(1);
      expect(after.bufferViews).toEqual(json.bufferViews);
    }
  });

  test("can go from a file with an empty animation", async () => {
    const { json, bin } = read(disk("chair.glb"));
    json.animations = [{ name: "none" }, { channels: [] }];
    const lamp = find(json, "Lamp");
    const kept = await saved(await open(write(json, bin)), remove(lamp));
    expect(kept.json.animations).toEqual(json.animations);
    const { json: plain, bin: data } = plainChair();
    plain.animations = json.animations;
    const after = await saved(await open(write(plain, data)), remove(lamp));
    expect(after.json.animations).toEqual(json.animations);
  });

  test("leaves the bones that another one needs", async () => {
    const { json, bin } = read(disk("bones.glb"));
    const [box, lower, upper] = [find(json, "box"), find(json, "lower"), find(json, "upper")];
    // A hat on the upper bone, and the box a second time
    json.nodes.push({ name: "hat", mesh: 0 }, { ...json.nodes[box], name: "second" });
    json.nodes[upper].children = [json.nodes.length - 2];
    json.nodes[0].children.push(json.nodes.length - 1);
    const file = await open(write(json, bin));
    const after = (await saved(file, remove(upper, box))).json;
    // The bone is still there, but not the hat. The box is no bone, so it is gone.
    expect(after.nodes.map((n: Json) => n.name)).toEqual([
      ...["Armature", "lower", "upper", "hat", "second"],
    ]);
    expect(after.nodes[3]).toEqual({ name: "hat" });
    expect(after.skins[0].joints).toEqual([lower, upper]);
    expect(after.nodes[4]).toMatchObject({ mesh: 0, skin: 0 });
    // Nothing needs the bones without the last shape on them.
    const none = (await saved(file, remove(0))).json;
    expect(none.nodes ?? []).toEqual([]);
    expect(none.skins).toBeUndefined();
  });

  test("takes its rows out of the animations", async () => {
    const before = read(disk("moves.glb")).json;
    const file = await open(disk("moves.glb"));
    const morph = (await saved(file, remove(4))).json;
    expect(morph.animations[0].channels).toEqual(before.animations[0].channels.slice(0, 4));
    expect(morph.animations[0].samplers).toHaveLength(4);
    expect(morph.animations[1].channels).toHaveLength(1);
    // The second animation only moves the first part.
    const first = (await saved(file, remove(0))).json;
    expect(first.animations.map((a: Json) => a.name)).toEqual(["all"]);
    const nodes = first.animations[0].channels.map((c: Json) => c.target.node);
    expect(nodes).toEqual([0, 1, 2, 3]);
    const samplers = first.animations[0].channels.map((c: Json) => c.sampler);
    expect(samplers).toEqual([0, 1, 2, 3]);
    // A part that was moved as well needs no node around it.
    const edits = { ...remove(0), moves: new Map([[0, STILL]]) };
    expect((await saved(file, edits)).json.nodes).toHaveLength(4);
  });

  test("changes no number in a file with an extension that nobody knows", async () => {
    const { json, bin } = read(disk("moves.glb"));
    json.extensionsUsed.push("VRMC_vrm");
    json.extensions = { VRMC_vrm: { humanoid: { humanBones: { head: { node: 4 } } } } };
    // Its only row would go.
    json.animations.push({
      name: "face",
      ...{ channels: [json.animations[0].channels[4]], samplers: json.animations[0].samplers },
    });
    const file = await open(write(json, bin));
    const after = await saved(file, remove(0, 4));
    const { animations, nodes, ...rest } = after.json;
    const { animations: before, nodes: were, ...same } = json;
    expect(rest).toEqual(same);
    expect(Buffer.compare(after.bin, bin)).toBe(0);
    expect(nodes).toEqual([
      { translation: were[0].translation },
      ...were.slice(1, 4),
      { translation: were[4].translation },
    ]);
    // The node is still there, so it can still move.
    expect(animations[0].channels).toEqual(before[0].channels.slice(0, 4));
    expect(animations[1]).toEqual(before[1]);
    expect(animations[2].name).toBe("face");
    expect(animations[2].channels).toEqual([{ sampler: 4, target: { path: "weights" } }]);
  });
});

describe("a material", () => {
  test("changes for all where it is", async () => {
    const { json, bin } = read(disk("chair.glb"));
    const file = await open(disk("chair.glb"));
    const after = await saved(file, all(1, { color: 0xff0000 }));
    const pbr = json.materials[1].pbrMetallicRoughness;
    pbr.baseColorFactor = [1, 0, 0, 1];
    expect(after.json).toEqual(json);
    expect(Buffer.compare(after.bin, bin)).toBe(0);
  });

  test("gets a copy for some of the parts, without their data", async () => {
    const { json, bin } = read(disk("chair.glb"));
    const file = await open(disk("chair.glb"));
    const legs = [find(json, "Leg 1"), find(json, "Leg 2")];
    const after = await saved(file, own(1, { metal: 1, roughness: 0.123 }, ...legs));
    const { materials, meshes, nodes, ...rest } = after.json;
    expect(materials.slice(0, 3)).toEqual(json.materials);
    expect(materials[3]).toEqual({
      name: "wood",
      pbrMetallicRoughness: {
        ...json.materials[1].pbrMetallicRoughness,
        ...{ metallicFactor: 1, roughnessFactor: 0.123 },
      },
    });
    // Both have the same new shape.
    expect([materials.length, meshes.length]).toEqual([4, 4]);
    expect(meshes.slice(0, 3)).toEqual(json.meshes);
    expect(meshes[3].primitives[0]).toEqual({ ...json.meshes[1].primitives[0], material: 3 });
    for (const n of legs) json.nodes[n].mesh = 3;
    expect(nodes).toEqual(json.nodes);
    const { materials: _m, meshes: _s, nodes: _n, ...same } = json;
    expect(rest).toEqual(same);
    expect(Buffer.compare(after.bin, bin)).toBe(0);
  });

  test("stays for the variants of others, and changes in its own", async () => {
    const { json, bin } = read(disk("moves.glb"));
    const mappings = (material: number) => ({
      extensions: { KHR_materials_variants: { mappings: [{ material, variants: [0] }] } },
    });
    json.extensionsUsed.push("KHR_materials_variants");
    json.extensions = { KHR_materials_variants: { variants: [{ name: "b" }] } };
    // The second part can look like the first one, and the first one has a variant like itself.
    for (const i of [0, 1]) Object.assign(json.meshes[i].primitives[0], mappings(0));
    const file = await open(write(json, bin));
    const { materials, meshes, nodes } = (await saved(file, own(0, { color: 0 }, 0))).json;
    expect(materials.slice(0, -1)).toEqual(json.materials);
    const [mine, other] = [0, 1].map((n) => meshes[nodes[n].mesh].primitives[0]);
    expect(mine).toMatchObject({ material: 5, ...mappings(5) });
    expect(other).toEqual(json.meshes[1].primitives[0]);
  });

  test("that is added is not what a wrong number points at", async () => {
    const { json, bin } = read(disk("chair.glb"));
    const [one, other] = [find(json, "Leg 1"), find(json, "Lamp")];
    json.meshes[2].primitives[0].material = json.materials.length;
    json.nodes.push({ name: "nothing", mesh: json.meshes.length });
    json.scenes[0].nodes.push(json.nodes.length - 1);
    const file = await open(write(json, bin));
    const after = (await saved(file, own(1, { color: 0 }, one))).json;
    expect(after.nodes.at(-1)).toEqual({ name: "nothing" });
    expect(after.meshes[after.nodes[other].mesh].primitives[0].material).toBeUndefined();
  });

  test("needs no copy when nothing else has it", async () => {
    const { json } = read(disk("moves.glb"));
    const after = await saved(await open(disk("moves.glb")), own(2, { color: 0 }, 2));
    json.materials[2].pbrMetallicRoughness.baseColorFactor = [0, 0, 0, 1];
    expect(after.json).toEqual(json);
  });

  test("of its own wins over the one for all", async () => {
    const { json } = read(disk("chair.glb"));
    const [one, other] = [find(json, "Leg 1"), find(json, "Leg 2")];
    const paint = { all: { metal: 1, color: 0xffffff }, own: new Map([[one, { color: 0 }]]) };
    const after = (await saved(await open(disk("chair.glb")), { paints: new Map([[1, paint]]) }))
      .json;
    const look = (n: number) =>
      lookOf(after.materials[after.meshes[after.nodes[n].mesh].primitives[0].material]);
    expect(look(one)).toMatchObject({ metal: 1, color: 0 });
    expect(look(other)).toMatchObject({ metal: 1, color: 0xffffff });
  });

  test("is made for surfaces without one", async () => {
    const { json, bin } = read(disk("quad.glb"));
    delete json.materials;
    delete json.meshes[0].primitives[0].material;
    const file = await open(write(json, bin));
    expect(file.materials(file.shapes[0] as number)).toEqual([NONE]);
    const after = (await saved(file, all(NONE, { color: 0x00ff00 }))).json;
    expect(after.materials).toEqual([{ pbrMetallicRoughness: { baseColorFactor: [0, 1, 0, 1] } }]);
    expect(after.meshes[0].primitives[0].material).toBe(0);
  });

  test("is see-through below 1, and has its own mode again at 1", async () => {
    const { json, bin } = read(disk("quad.glb"));
    const pbr = { baseColorFactor: [1, 1, 1, 0.8] };
    const mode = async (material: Json, opacity: number) => {
      json.materials = [material];
      return (await saved(await open(write(json, bin)), all(0, { opacity }))).json.materials[0];
    };
    const cut = { pbrMetallicRoughness: pbr, alphaMode: "MASK", alphaCutoff: 0.3 };
    const half = { pbrMetallicRoughness: { baseColorFactor: [1, 1, 1, 0.5] }, alphaMode: "BLEND" };
    const full = { pbrMetallicRoughness: { baseColorFactor: [1, 1, 1, 1] }, alphaMode: "BLEND" };
    expect(await mode(cut, 0.5)).toEqual(half);
    expect(await mode(cut, 1)).toEqual(cut);
    expect(await mode({ ...full }, 0.5)).toEqual(half);
    expect(await mode({ ...half }, 1)).toEqual(full);
  });

  test("of the older kind changes in both of its places", async () => {
    const file = await open(disk("old-material.glb"));
    const before = file.json.materials[0];
    expect(lookOf(before)).toMatchObject({ roughness: 1, image: true });
    expect(lookOf(before)).not.toHaveProperty("metal");
    const look = { color: 0xffffff, roughness: 0.25, image: false };
    const [m] = (await saved(file, all(0, look))).json.materials;
    const old = m.extensions.KHR_materials_pbrSpecularGlossiness;
    expect(old).toMatchObject({ diffuseFactor: [1, 1, 1, 1], glossinessFactor: 0.75 });
    expect(old.diffuseTexture).toBeUndefined();
    expect(m.pbrMetallicRoughness).toMatchObject({
      ...{ baseColorFactor: [1, 1, 1, 1], roughnessFactor: 0.25 },
    });
    expect(lookOf(m)).toEqual({ color: 0xffffff, opacity: 1, roughness: 0.25 });
  });

  test("of the older kind keeps the color for others when only the opacity changes", async () => {
    // Gold, which is black in the older kind
    const pbr = { baseColorFactor: [1, 0.75, 0.25, 1] };
    const { json, bin } = read(disk("old-material.glb"));
    const [m] = json.materials;
    Object.assign(m, { pbrMetallicRoughness: pbr });
    m.extensions.KHR_materials_pbrSpecularGlossiness.diffuseFactor = [0, 0, 0, 1];
    const after = (await saved(await open(write(json, bin)), all(0, { opacity: 0.5 }))).json;
    const [now] = after.materials;
    expect(now.pbrMetallicRoughness.baseColorFactor).toEqual([1, 0.75, 0.25, 0.5]);
    const old = now.extensions.KHR_materials_pbrSpecularGlossiness;
    expect(old.diffuseFactor).toEqual([0, 0, 0, 0.5]);
  });

  test("has only what can be seen of it", () => {
    expect(lookOf()).toEqual({ color: 0xffffff, opacity: 1, metal: 1, roughness: 1 });
    expect(lookOf({ extensions: { KHR_materials_unlit: {} } })).toEqual({
      ...{ color: 0xffffff, opacity: 1 },
    });
    const file = new Document({
      nodes: [{ mesh: 0 }],
      meshes: [{ primitives: [{ mode: 0, attributes: {} }] }],
    });
    expect(file.materials(0)).toEqual([]);
  });

  test("keeps every color through the file", () => {
    for (let c = 0; c < 256; c++) {
      const m = {};
      change(m, { color: c * 0x010101 });
      expect(lookOf(m).color).toBe(c * 0x010101);
    }
  });
});

const kinds = async (data: Uint8Array) => {
  const { issues } = await validateBytes(data, { maxIssues: 0 });
  const errors = issues.messages.filter((m: { severity: number }) => m.severity === 0);
  return new Set(errors.map((m: { code: string }) => m.code));
};
test.each([...ALONE, "chair.glb"])("adds no mistakes to two of %s", async (name) => {
  const data = twice(disk(name), [1, 0, 0]);
  const file = await open(data);
  const before = await kinds(data);
  const look = { color: 0x123456, metal: 0.5, roughness: 0.5, opacity: 0.5, image: false };
  const [one = 0] = file.shapes;
  const [material = 0] = file.materials(one);
  for (const edits of [
    remove(one),
    remove(file.json.nodes.length - 1),
    own(material, look, one),
    all(material, look),
    { ...remove(one), ...all(material, look) },
  ]) {
    const after = await kinds(await save(file, edits));
    expect([...after].filter((code) => !before.has(code))).toEqual([]);
  }
});
