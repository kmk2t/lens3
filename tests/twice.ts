// Makes a model with two parts out of every GLB, so that one of them can be deleted.
import { KINDS, refs } from "../packages/viewer/src/edit/compact.ts";

// biome-ignore lint/suspicious/noExplicitAny: the JSON of a file, with whatever is in it
type Json = any;

export function read(glb: Uint8Array): { json: Json; bin: Uint8Array } {
  const view = new DataView(glb.buffer, glb.byteOffset);
  const end = 20 + view.getUint32(12, true);
  return {
    json: JSON.parse(new TextDecoder().decode(glb.subarray(20, end))),
    bin: glb.subarray(end + 8),
  };
}

export function write(json: Json, bin: Uint8Array): Uint8Array<ArrayBuffer> {
  const text = new TextEncoder().encode(JSON.stringify(json));
  const long = text.length + (-text.length & 3);
  const out = new Uint8Array(28 + long + bin.length).fill(0x20, 20, 20 + long);
  const view = new DataView(out.buffer);
  const head = [0x46546c67, 2, out.length, long, 0x4e4f534a];
  for (const [i, v] of head.entries()) view.setUint32(i * 4, v, true);
  out.set(text, 20);
  view.setUint32(20 + long, bin.length, true);
  view.setUint32(24 + long, 0x004e4942, true);
  out.set(bin, 28 + long);
  return out;
}

/**
 * The model and a copy of it that is moved. Nothing is shared: also the data is there twice. The
 * last node has all of the copy in it. With `sharing`, both have the same materials.
 */
export function twice(
  glb: Uint8Array,
  by: readonly number[],
  sharing = false,
): Uint8Array<ArrayBuffer> {
  const { json, bin } = read(glb);
  const before = Object.fromEntries(KINDS.map((kind) => [kind, json[kind]?.length ?? 0]));
  const copy = (kind: string, e: Json) => {
    const made = structuredClone(e);
    refs(kind, made, (holder, key, to) => {
      if (holder[key] !== undefined) holder[key] += before[to];
    });
    return made;
  };
  for (const kind of KINDS) {
    if (json[kind]) json[kind].push(...json[kind].map((e: Json) => copy(kind, e)));
  }
  for (const view of json.bufferViews.slice(before.bufferViews)) {
    for (const v of [view, view.extensions?.EXT_meshopt_compression]) {
      if (v?.buffer === 0) v.byteOffset = (v.byteOffset ?? 0) + bin.length;
    }
  }
  for (const a of json.animations ?? []) {
    const { samplers, channels } = copy("animations", a);
    for (const c of channels) c.sampler += samplers.length;
    a.samplers.push(...samplers);
    a.channels.push(...channels);
  }
  if (sharing) {
    for (const mesh of json.meshes.slice(before.meshes)) {
      for (const p of mesh.primitives) {
        if (p.material !== undefined) p.material -= before.materials ?? 0;
      }
    }
  }
  const [scene] = json.scenes;
  const children = copy("scenes", scene).nodes;
  scene.nodes.push(json.nodes.push({ name: "copy", children, translation: by }) - 1);
  json.buffers[0].byteLength = bin.length * 2;
  const both = new Uint8Array(bin.length * 2);
  both.set(bin);
  both.set(bin, bin.length);
  return write(json, both);
}
