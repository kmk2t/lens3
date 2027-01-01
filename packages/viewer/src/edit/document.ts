// The file that is saved is the file that was opened, with only the edited places changed. What
// miru3d does not know (extensions, extras, more scenes) goes through as it is.
import type { Kept } from "../files.ts";
import { imageType } from "../image-type.ts";
import { compact, isKnown, used } from "./compact.ts";
import { EditError } from "./error.ts";
import { change, type Look } from "./look.ts";
import { join, type Motion, multiply, type Quat, short, toMatrix, unit, type Vec } from "./math.ts";

type Bytes = Uint8Array<ArrayBuffer>;
// biome-ignore lint/suspicious/noExplicitAny: the JSON of a file, with whatever is in it
type Json = any;

/** What was changed of one material. Of two that say something, `own` wins. */
export interface Paint {
  readonly all: Partial<Look>;
  /** By node */
  readonly own: ReadonlyMap<number, Partial<Look>>;
}
/** All that was edited. It is never changed in place, so an older one is an undo. */
export interface Edits {
  /** By node */
  readonly moves: ReadonlyMap<number, Motion>;
  /** Nodes that are gone, with everything below them */
  readonly removed: ReadonlySet<number>;
  /** By material. `NONE` is for surfaces without one. */
  readonly paints: ReadonlyMap<number, Paint>;
}
export const NOTHING: Edits = { moves: new Map(), removed: new Set(), paints: new Map() };
export const NONE = -1;

export const paintOf = (paint: Paint | undefined, node: number): Partial<Look> => ({
  ...paint?.all,
  ...paint?.own.get(node),
});
/** The same for two that look the same */
export const keyOf = ({ color, opacity, metal, roughness, image }: Partial<Look>): string =>
  JSON.stringify([color, opacity, metal, roughness, image]);

const JSON_CHUNK = 0x4e4f534a;
const BIN_CHUNK = 0x004e4942;

export class Document {
  readonly json: Json;
  readonly parents: readonly (number | undefined)[];
  /** The nodes at the top of the scene that is shown */
  readonly roots: readonly number[];
  /** The nodes with a shape that is shown, in the order of the scene */
  readonly shapes: readonly number[];
  /** The numbers of the shapes and the images, byte by byte as they came */
  readonly #bin: Bytes | undefined;
  /** Images that are still files of their own, see `embed` */
  readonly leftOut: readonly string[];
  /** Chunks of a GLB after those two. Nobody knows any yet. */
  readonly #rest: Bytes;
  readonly #animated = new Set<number>();
  /** For what is on or below a bone, the bone that has no other one above it */
  readonly #top = new Map<number, number>();

  constructor(json: Json, bin?: Bytes, rest: Bytes = new Uint8Array(), leftOut: string[] = []) {
    this.json = json;
    this.leftOut = leftOut;
    this.#bin = bin;
    this.#rest = rest;
    const nodes: Json[] = json.nodes ?? [];
    // The renderer passes over numbers of nodes that do not exist. Here they would get in the way:
    // a node that is added when saving could be the one they mean.
    const known = (list: Json = []): number[] => {
      for (const n of list) {
        if (!Number.isInteger(n) || n < 0 || n >= nodes.length) {
          throw new EditError("broken", `there is no node ${n}`);
        }
      }
      return list;
    };
    const parents: (number | undefined)[] = nodes.map(() => undefined);
    nodes.forEach((n, i) => {
      for (const c of known(n.children)) {
        if (parents[c] !== undefined) throw new EditError("broken", "a node has two parents");
        parents[c] = i;
      }
    });
    this.parents = parents;
    const free = [...nodes.keys()].filter((i) => parents[i] === undefined);
    // Parents first. Nodes in a loop have no way in.
    const order = free.flatMap((n) => this.below(n));
    if (order.length !== nodes.length) throw new EditError("broken", "the nodes form a loop");
    const tops = new Set(known(json.scenes?.[json.scene ?? 0]?.nodes));
    this.roots = tops.size ? [...tops].filter((n) => !this.isBelow(n, tops)) : free;
    this.shapes = this.roots.flatMap((n) => this.shapesBelow(n));
    for (const { channels } of json.animations ?? []) {
      for (const { target } of channels ?? []) {
        const pointer = target?.extensions?.KHR_animation_pointer?.pointer;
        const node = target?.node ?? /^\/nodes\/(\d+)\//.exec(pointer)?.[1];
        if (node === undefined) continue;
        known([Number(node)]);
        if (target.path !== "weights") this.#animated.add(Number(node));
      }
    }
    const joints = new Set((json.skins ?? []).flatMap((s: Json) => known(s.joints)));
    for (const n of order) {
      const top = this.#top.get(parents[n] ?? -1) ?? (joints.has(n) ? n : undefined);
      if (top !== undefined) this.#top.set(n, top);
    }
  }

  static async open(files: Kept): Promise<Document> {
    const file = await files.read();
    if (!file) throw new EditError("read", "the file cannot be read");
    const view = new DataView(file.buffer, file.byteOffset, file.byteLength);
    if (file.length < 20 || view.getUint32(0, true) !== 0x46546c67) {
      return embed(parse(file), undefined, files, false);
    }
    const chunk = (at: number) => {
      if (at + 8 > file.length) return undefined;
      const end = at + 8 + view.getUint32(at, true);
      return { kind: view.getUint32(at + 4, true), data: file.subarray(at + 8, end), end };
    };
    const head = chunk(12);
    const next = head && chunk(head.end);
    const bin = next?.kind === BIN_CHUNK ? next : undefined;
    const rest = file.slice(bin?.end ?? head?.end, view.getUint32(8, true));
    return embed(parse(head?.data ?? file), bin?.data, files, true, rest);
  }

  /** "" when neither the node nor its shape has one */
  name(node: number): string {
    const { name, mesh } = this.json.nodes[node];
    return String(name || this.json.meshes?.[mesh]?.name || "");
  }
  /** The node and everything below it */
  below(node: number): number[] {
    const out: number[] = [];
    const next = [node];
    for (let n = next.pop(); n !== undefined; n = next.pop()) {
      out.push(n);
      for (const child of (this.json.nodes[n]?.children ?? []).toReversed()) next.push(child);
    }
    return out;
  }
  shapesBelow(node: number): number[] {
    return this.below(node).filter((n) => this.json.nodes[n]?.mesh !== undefined);
  }
  /** Whether something above the node is in `set` */
  isBelow(node: number, set: ReadonlySet<number>): boolean {
    for (let n = this.parents[node]; n !== undefined; n = this.parents[n]) {
      if (set.has(n)) return true;
    }
    return false;
  }

  /**
   * What has to move so that a part moves: the node itself, and for the shapes with bones the top
   * of those, because nothing else says where such a shape is. Shapes in `gone` do not count.
   */
  movable(node: number, gone: ReadonlySet<number> = new Set()): number[] {
    const wanted = new Set<number>();
    for (const n of this.shapesBelow(node)) {
      if (gone.has(n)) continue;
      const joints: number[] = this.json.skins?.[this.json.nodes[n].skin]?.joints ?? [];
      if (!joints.length) wanted.add(node);
      for (const joint of joints) wanted.add(this.#top.get(joint) ?? joint);
    }
    // The bones can be inside the part.
    const inside = this.below(node).some((n) => n !== node && wanted.has(n));
    if (inside || !wanted.size) wanted.add(node);
    return [...wanted].filter((n) => !this.isBelow(n, wanted));
  }

  /** The nodes of a set and everything below them */
  allBelow(nodes: Iterable<number>): Set<number> {
    return new Set([...nodes].flatMap((n) => this.below(n)));
  }
  /** The materials of the surfaces of a node. Points have none that could be changed. */
  materials(node: number, points = false): number[] {
    const all = this.#primitives(node).filter((p) => points || p.mode !== 0);
    return [...new Set(all.map((p) => this.#material(p)))];
  }
  #primitives(node: number): Json[] {
    return this.json.meshes?.[this.json.nodes[node].mesh]?.primitives ?? [];
  }
  #material({ material }: Json): number {
    return this.json.materials?.[material] ? material : NONE;
  }

  /** The GLB with the changes in it */
  save({ moves, removed, paints }: Edits): Blob {
    const json = structuredClone(this.json);
    const nodes: Json[] = json.nodes ?? [];
    const out = this.allBelow(removed);
    const known = isKnown(json);
    const gone = known ? this.#free(removed, out) : new Set<number>();
    this.#paint(json, paints, out);
    for (const i of out) {
      // Bones, or what an unknown extension could point at
      if (!gone.has(i)) for (const key of ["mesh", "skin", "weights"]) delete nodes[i][key];
    }
    if (out.size) this.#still(json, gone, out, known);
    const wrapped = new Map<number, number>();
    for (const [i, m] of moves) {
      if (gone.has(i)) continue;
      const n = nodes[i];
      if (this.#animated.has(i)) {
        // The animation says where the node is, so the move needs a node of its own.
        const { translation, rotation, scale } = placed({}, m);
        const name = `${n.name ?? "node"}.moved`;
        nodes.push({ name, children: [i], translation, rotation, scale });
        wrapped.set(i, nodes.length - 1);
      } else if (n.matrix) n.matrix = short(multiply(toMatrix(m), n.matrix));
      else Object.assign(n, placed(n, m));
    }
    const swap = (o: Json, key: string) => {
      if (!o[key]?.length) return;
      const left = o[key].filter((i: number) => !gone.has(i));
      o[key] = left.map((i: number) => wrapped.get(i) ?? i);
      if (!left.length) delete o[key];
    };
    if (wrapped.size || gone.size) {
      for (const n of nodes.slice(0, this.parents.length)) swap(n, "children");
      for (const s of json.scenes ?? []) swap(s, "nodes");
    }
    const left = known && out.size > 0;
    const bin = left ? compact(this.json, json, gone, this.#bin) : this.#bin;
    return pack(json, bin, this.#rest);
  }

  /** The nodes that can go: all in `out`, except for parts with a bone that something else needs */
  #free(removed: ReadonlySet<number>, out: ReadonlySet<number>): Set<number> {
    const nodes: Json[] = this.json.nodes ?? [];
    const users = new Map<number, number[]>();
    nodes.forEach(({ skin }, i) => {
      if (skin !== undefined) users.set(skin, [...(users.get(skin) ?? []), i]);
    });
    const needed = new Set<number>();
    (this.json.skins ?? []).forEach(({ joints, skeleton }: Json, i: number) => {
      // One that nothing used stays as well.
      if (users.get(i)?.every((n) => out.has(n))) return;
      for (const n of [...(joints ?? []), skeleton]) needed.add(n);
    });
    const tops = [...removed].filter((n) => !this.isBelow(n, removed)).map((n) => this.below(n));
    return new Set(tops.filter((all) => !all.some((n) => needed.has(n))).flat());
  }

  /** Takes out what the animations did with nodes that are gone, and with shapes that are. */
  #still(json: Json, gone: ReadonlySet<number>, out: ReadonlySet<number>, known: boolean): void {
    const moves = ({ target }: Json) => {
      const pointer = target?.extensions?.KHR_animation_pointer?.pointer;
      const [, node, path] = /^\/nodes\/(\d+)\/(\w+)/.exec(pointer) ?? [];
      const i = target?.node ?? Number(node);
      return !gone.has(i) && !(out.has(i) && (path ?? target?.path) === "weights");
    };
    const empty = new Set<Json>();
    for (const a of json.animations ?? []) {
      if (!a.channels?.length) continue;
      const used = new Set<number>(a.channels.map((c: Json) => c.sampler));
      const left = a.channels.filter(moves);
      if (left.length === a.channels.length) continue;
      if (!left.length && !known) {
        // An animation needs a channel, and the ones after this one need their numbers.
        const [first] = a.channels;
        first.target = { path: first.target.path };
        left.push(first);
      }
      if (!left.length) empty.add(a);
      a.channels = left;
      const stays = new Set<number>(left.map((c: Json) => c.sampler));
      const kept = [...(a.samplers ?? []).keys()].filter((i) => stays.has(i) || !used.has(i));
      a.samplers = kept.map((i) => a.samplers[i]);
      for (const c of left) c.sampler = kept.indexOf(c.sampler);
    }
    if (!empty.size) return;
    json.animations = json.animations.filter((a: Json) => !empty.has(a));
    if (!json.animations.length) delete json.animations;
  }

  /**
   * A material that looks the same everywhere is changed where it is. Otherwise it gets a copy, and
   * so does the shape that points at it, but not the numbers of the shape.
   */
  #paint(json: Json, paints: Edits["paints"], out: ReadonlySet<number>): void {
    if (!paints.size) return;
    // A number of nothing would be the number of what is added here.
    for (const n of json.nodes) if (!json.meshes?.[n.mesh]) delete n.mesh;
    for (const p of (json.meshes ?? []).flatMap((m: Json) => m.primitives ?? [])) {
      if (this.#material(p) === NONE) delete p.material;
    }
    /** What a surface has when someone chooses another variant of the product */
    const variants = (p: Json): Json[] =>
      (p.extensions?.KHR_materials_variants?.mappings ?? []).filter(
        (m: Json) => this.#material(m) !== NONE,
      );
    const nodes = [...this.parents.keys()].filter((n) => !out.has(n) && this.#primitives(n).length);
    const users = new Map<number, number[]>();
    const shapes = new Map<number, number[]>();
    const note = (map: Map<number, number[]>, key: number, n: number) => {
      const list = map.get(key);
      if (list) list.push(n);
      else map.set(key, [n]);
    };
    for (const n of nodes) {
      const others = this.#primitives(n).flatMap(variants);
      const all = [...this.materials(n, true), ...others.map((m) => m.material)];
      for (const m of new Set(all)) note(users, m, n);
      note(shapes, this.json.nodes[n].mesh, n);
    }
    /** For a node, the numbers of its new materials */
    const news = new Map<number, Map<number, number>>();
    for (const [material, paint] of paints) {
      const keys = new Map<string, number[]>();
      for (const n of users.get(material) ?? []) {
        const key = keyOf(paintOf(paint, n));
        keys.set(key, [...(keys.get(key) ?? []), n]);
      }
      const first = keys.values().next().value?.[0];
      // What nothing with a change of its own uses can be changed for all.
      const here = keys.size === 1 && first !== undefined ? paintOf(paint, first) : paint.all;
      if (material !== NONE) change(json.materials[material], here);
      for (const [key, list] of keys) {
        const look = paintOf(paint, list[0] as number);
        if (key === keyOf(material === NONE ? {} : here)) continue;
        json.materials ??= [];
        const made = structuredClone(this.json.materials?.[material] ?? {});
        change(made, look);
        json.materials.push(made);
        for (const n of list) {
          const own = news.get(n) ?? new Map<number, number>();
          news.set(n, own.set(material, json.materials.length - 1));
        }
      }
    }
    const copies = new Map<string, number>();
    for (const [n, own] of news) {
      const { mesh } = this.json.nodes[n];
      const key = JSON.stringify([mesh, ...own]);
      let made = copies.get(key);
      if (made === undefined) {
        const same = (o: number) => JSON.stringify([mesh, ...(news.get(o) ?? [])]) === key;
        const all = shapes.get(mesh)?.every(same);
        made = all ? mesh : json.meshes.push(structuredClone(json.meshes[mesh])) - 1;
        for (const p of json.meshes[made as number].primitives) {
          for (const holder of [p, ...variants(p)]) {
            const to = own.get(this.#material(holder));
            if (to !== undefined) holder.material = to;
          }
        }
        copies.set(key, made as number);
      }
      json.nodes[n].mesh = made;
    }
  }
}

/** The translation, rotation and scale of a node after a move */
function placed(n: Json, m: Motion) {
  const own: Motion = {
    move: (n.translation ?? [0, 0, 0]) as Vec,
    turn: unit((n.rotation ?? [0, 0, 0, 1]) as Quat),
    scale: 1,
  };
  const { move, turn } = join(m, own);
  const scale = (n.scale ?? [1, 1, 1]).map((v: number) => v * m.scale);
  return { translation: short(move), rotation: short(turn), scale: short(scale) };
}

function parse(bytes: Bytes): Json {
  const text = new TextDecoder().decode(bytes);
  try {
    return JSON.parse(text);
  } catch {}
  try {
    // Line breaks in names and zeros at the end are wrong, and still the model can be seen.
    return JSON.parse(text.replace(/\p{Cc}/gu, " "));
  } catch (e) {
    throw new EditError("broken", String(e));
  }
}

function pack(json: Json, bin: Bytes | undefined, rest: Bytes): Blob {
  const text = new TextEncoder().encode(JSON.stringify(json));
  const chunk = (kind: number, data: Bytes, fill: number) => {
    const pad = new Uint8Array(-data.length & 3).fill(fill);
    return [new Uint32Array([data.length + pad.length, kind]), data, pad];
  };
  const parts = [...chunk(JSON_CHUNK, text, 0x20), ...(bin ? chunk(BIN_CHUNK, bin, 0) : []), rest];
  const size = parts.reduce((sum, p) => sum + p.byteLength, 12);
  if (size > 0xffffffff) throw new EditError("too-large", "a GLB cannot hold more than 4 GB");
  const head = new Uint32Array([0x46546c67, 2, size]);
  return new Blob([head, ...parts], { type: "model/gltf-binary" });
}

/** `%20` and the like as bytes. What is no such code stays as it is. */
function percent(text: string): Bytes {
  const from = new TextEncoder().encode(text);
  const out: number[] = [];
  for (let i = 0; i < from.length; i++) {
    const code = from[i] === 0x25 ? String.fromCharCode(...from.subarray(i + 1, i + 3)) : "";
    if (/^[\da-f]{2}$/i.test(code)) {
      out.push(Number.parseInt(code, 16));
      i += 2;
    } else out.push(from[i] ?? 0);
  }
  return new Uint8Array(out);
}
/** The name of a file as it is on the disk, the same as in crates/uri */
function fileName(uri: string): string {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(percent(uri));
  } catch {
    return uri;
  }
}
/** Not with `fetch`, which the policy of a page can forbid. */
function fromData(uri: string): { mime: string; bytes: Bytes } {
  const comma = uri.indexOf(",");
  const head = uri.slice("data:".length, comma);
  const body = uri.slice(comma + 1);
  const mime = head.split(";")[0] ?? "";
  if (!head.endsWith(";base64")) return { mime, bytes: percent(body) };
  const text = atob(body.replaceAll("-", "+").replaceAll("_", "/"));
  return { mime, bytes: Uint8Array.from(text, (c) => c.charCodeAt(0)) };
}

const MIMES: Record<string, string> = { tga: "image/x-tga" };

/**
 * Puts the buffers and images that are in other files into the one chunk that a GLB has. An image
 * that was found by its name only and that no surface has stays outside: nobody sees it, and it may
 * be another one than the model means. Who saves the model would give it away without knowing.
 */
async function embed(
  json: Json,
  bin: Bytes | undefined,
  files: Kept,
  glb: boolean,
  rest?: Bytes,
): Promise<Document> {
  const buffers: Json[] = json.buffers ?? [];
  const images: Json[] = json.images ?? [];
  // In a GLB, data in the JSON can stay there.
  const isOutside = ({ uri }: Json) => Boolean(uri) && !(glb && uri.startsWith("data:"));
  if (!buffers.some(isOutside) && !images.some(isOutside)) return new Document(json, bin, rest);

  const read = async (uri: string) => {
    if (uri.startsWith("data:")) return fromData(uri);
    const name = fileName(uri);
    const bytes = await files.read(name);
    if (!bytes) return undefined;
    const type = imageType(bytes) || (/\.tga$/i.test(name) ? "tga" : "");
    return { mime: MIMES[type] ?? (type && `image/${type}`), bytes };
  };
  const parts: Bytes[] = [];
  let size = 0;
  const put = (data: Bytes) => {
    const at = size;
    const pad = new Uint8Array(-data.length & 3);
    parts.push(data, pad);
    size += data.length + pad.length;
    return at;
  };

  const own = (b: Json, i: number) => (i === 0 && !b.uri ? bin : undefined);
  const found = await Promise.all(
    buffers.map(async (b, i) => (isOutside(b) ? (await read(b.uri))?.bytes : own(b, i))),
  );
  const starts = found.map((data) => data && put(data));
  // Those without data stay. They stand in for compressed ones, for readers that do not know those.
  const kept = buffers.filter((_, i) => !found[i]);
  json.bufferViews ??= [];
  for (const view of json.bufferViews) {
    const { EXT_meshopt_compression: ext, KHR_meshopt_compression: khr } = view.extensions ?? {};
    for (const at of [view, ext, khr]) {
      if (!at) continue;
      const start = starts[at.buffer];
      if (start === undefined) at.buffer = 1 + kept.indexOf(buffers[at.buffer]);
      else Object.assign(at, { buffer: 0, byteOffset: (at.byteOffset ?? 0) + start });
    }
  }
  const { images: seen } = used(json);
  const nameAt = (i: number) => (isOutside(images[i]) ? fileName(images[i].uri) : undefined);
  const needed = new Set([...seen].map(nameAt));
  const leftOut: string[] = [];
  for (const image of images) {
    if (!isOutside(image)) continue;
    const file = await read(image.uri);
    if (!file) continue;
    const name = fileName(image.uri);
    if (!needed.has(name) && files.notes.get(name) === "elsewhere") {
      leftOut.push(name);
      continue;
    }
    if (!image.uri.startsWith("data:")) image.name ??= name.split(/[\\/]/).at(-1);
    image.mimeType ??= file.mime || undefined;
    delete image.uri;
    const byteLength = file.bytes.length;
    image.bufferView =
      json.bufferViews.push({ buffer: 0, byteOffset: put(file.bytes), byteLength }) - 1;
  }
  const { uri: _, ...first } = buffers.find((_, i) => found[i]) ?? {};
  json.buffers = [{ ...first, byteLength: size }, ...kept];
  const all = new Uint8Array(await new Blob(parts).arrayBuffer());
  return new Document(json, all, rest, leftOut);
}
