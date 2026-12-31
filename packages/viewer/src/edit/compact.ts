// Takes what only the deleted parts used out of a file. To leave them out of the scene is not
// enough: Blender also reads what is in no scene. What nothing used before stays, because someone
// put it there.

// biome-ignore lint/suspicious/noExplicitAny: the JSON of a file, with whatever is in it
type Json = any;
type Bytes = Uint8Array<ArrayBuffer>;

/** Extensions with no numbers of things in the file, except for those that `refs` knows */
const KNOWN = new Set([
  ...["EXT_meshopt_compression", "KHR_meshopt_compression", "KHR_draco_mesh_compression"],
  ...["KHR_mesh_quantization", "KHR_lights_punctual", "KHR_texture_transform"],
  ...["KHR_texture_basisu", "EXT_texture_webp", "EXT_texture_avif"],
  ...["KHR_materials_unlit", "KHR_materials_pbrSpecularGlossiness", "KHR_materials_variants"],
  ...["KHR_materials_emissive_strength", "KHR_materials_clearcoat", "KHR_materials_ior"],
  ...["KHR_materials_sheen", "KHR_materials_specular", "KHR_materials_transmission"],
  ...["KHR_materials_volume", "KHR_materials_iridescence", "KHR_materials_anisotropy"],
  ...["KHR_materials_dispersion", "KHR_materials_diffuse_transmission"],
]);
/** Whether things in the file can get other numbers. An unknown extension could point at them. */
export const isKnown = (json: Json): boolean =>
  [...(json.extensionsUsed ?? []), ...Object.keys(json.extensions ?? {})].every((e) =>
    KNOWN.has(e),
  );

export const KINDS = [
  ...["nodes", "meshes", "skins", "materials", "textures", "samplers", "images"],
  ...["accessors", "bufferViews"],
] as const;
/** Everything that can go. Animations and scenes only point at things. */
type Kind = (typeof KINDS)[number];

/** Calls `at` for every place in a thing that can hold the number of another one. */
export function refs(
  kind: string,
  e: Json,
  at: (holder: Json, key: string | number, to: Kind) => void,
) {
  const all = (list: Json, to: Kind) => {
    for (const key of Object.keys(list ?? {})) at(list, key, to);
  };
  if (kind === "scenes") all(e.nodes, "nodes");
  else if (kind === "nodes") {
    all(e.children, "nodes");
    at(e, "mesh", "meshes");
    at(e, "skin", "skins");
  } else if (kind === "animations") {
    for (const s of e.samplers ?? []) {
      for (const key of ["input", "output"]) at(s, key, "accessors");
    }
    for (const c of e.channels ?? []) if (c.target) at(c.target, "node", "nodes");
  } else if (kind === "skins") {
    all(e.joints, "nodes");
    at(e, "skeleton", "nodes");
    at(e, "inverseBindMatrices", "accessors");
  } else if (kind === "meshes") {
    for (const p of e.primitives ?? []) {
      for (const list of [p.attributes, ...(p.targets ?? [])]) all(list, "accessors");
      at(p, "indices", "accessors");
      at(p, "material", "materials");
      const { KHR_draco_mesh_compression: draco, KHR_materials_variants: variants } =
        p.extensions ?? {};
      if (draco) at(draco, "bufferView", "bufferViews");
      for (const m of variants?.mappings ?? []) at(m, "material", "materials");
    }
  } else if (kind === "materials") {
    // In all of the extensions as well, they are in things with such a name.
    for (const [key, value] of Object.entries<Json>(e)) {
      if (!value || typeof value !== "object" || key === "extras") continue;
      if (key.endsWith("Texture")) at(value, "index", "textures");
      else refs(kind, value, at);
    }
  } else if (kind === "textures") {
    at(e, "sampler", "samplers");
    for (const t of [e, ...Object.values<Json>(e.extensions ?? {})]) at(t, "source", "images");
  } else if (kind === "images") at(e, "bufferView", "bufferViews");
  else if (kind === "accessors") {
    for (const a of [e, e.sparse?.indices, e.sparse?.values])
      if (a) at(a, "bufferView", "bufferViews");
  }
}

type Found = Record<Kind, Set<number>>;
/** Adds what the nodes, the animations and the things in `found` use. */
function follow(json: Json, found: Found): Found {
  const from = (kind: string, e: Json) =>
    refs(kind, e, (holder, key, to) => {
      const i = holder[key];
      if (to === "nodes" || i === undefined || found[to].has(i)) return;
      found[to].add(i);
      if (json[to]?.[i]) from(to, json[to][i]);
    });
  for (const a of json.animations ?? []) from("animations", a);
  for (const kind of KINDS) {
    for (const i of [...found[kind]]) if (json[kind]?.[i]) from(kind, json[kind][i]);
  }
  return found;
}
/** What the nodes and the animations use, whether they are in a scene or not */
export const used = (json: Json): Found =>
  follow(
    json,
    kinds((kind) => new Set(kind === "nodes" ? (json.nodes ?? []).keys() : [])),
  );
const kinds = <T>(make: (kind: Kind) => T) =>
  Object.fromEntries(KINDS.map((kind) => [kind, make(kind)])) as Record<Kind, T>;

const SIZES: Record<number, number> = { 5120: 1, 5121: 1, 5122: 2, 5123: 2, 5125: 4, 5126: 4 };
const NUMBERS: Record<string, number> = {
  ...{ SCALAR: 1, VEC2: 2, VEC3: 3, VEC4: 4, MAT2: 4, MAT3: 9, MAT4: 16 },
};
type Span = readonly [start: number, end: number];

/** Where in the data the numbers of an accessor are. `undefined` when that is not clear. */
function spanOf(a: Json, view: Json): Span | undefined {
  const one = SIZES[a.componentType] ?? 0;
  const size = one * (NUMBERS[a.type] ?? 0);
  // The columns of a matrix of small numbers have gaps.
  if (!size || (one < 4 && a.type.startsWith("MAT"))) return undefined;
  const [from, at, stride] = [view.byteOffset ?? 0, a.byteOffset ?? 0, view.byteStride];
  if (!stride) return [from + at, from + at + size * a.count];
  // Whole rows: some readers take all of them at once, also what is around the numbers in a row.
  const start = Math.floor(at / stride) * stride;
  return [from + start, from + Math.min(start + stride * a.count, view.byteLength)];
}

/** The places of a view in the data that comes with the JSON, also when it is compressed */
const placesOf = (view: Json): Json[] => {
  const { EXT_meshopt_compression: ext, KHR_meshopt_compression: khr } = view.extensions ?? {};
  return [view, ext, khr].filter((v) => v?.buffer === 0);
};

/** The parts of the data that only things use that go. They start and end at a multiple of 4. */
function unused(json: Json, stays: Found): Span[] {
  // Many shapes can be in one view. Only with nothing else in it can a part of it go.
  const inside = new Map<number, Json[]>();
  const whole = new Set<number>();
  for (const kind of KINDS) {
    (json[kind] ?? []).forEach((e: Json, i: number) => {
      refs(kind, e, (holder, key, to) => {
        const view = holder[key];
        if (to !== "bufferViews" || view === undefined) return;
        if (holder !== e || kind !== "accessors") whole.add(view);
        else {
          const list = inside.get(view) ?? [];
          inside.set(view, list);
          list.push({ ...e, stays: stays[kind].has(i) });
        }
      });
    });
  }
  const spans: { span: Span; stays: boolean }[] = [];
  (json.bufferViews ?? []).forEach((view: Json, i: number) => {
    const all = (inside.get(i) ?? []).map((a) => ({ span: spanOf(a, view), stays: a.stays }));
    const clear = !view.extensions && view.buffer === 0 && !whole.has(i);
    if (stays.bufferViews.has(i) && clear && all.length && all.every((a) => a.span)) {
      spans.push(...(all as typeof spans));
      return;
    }
    for (const { byteOffset = 0, byteLength } of placesOf(view)) {
      const span: Span = [byteOffset, byteOffset + byteLength];
      spans.push({ span, stays: stays.bufferViews.has(i) });
    }
  });
  const edges = spans.flatMap(({ span: [start, end], stays }) => [
    { at: start, by: 1, stays },
    // With the zeros that fill up the last four bytes
    { at: stays ? end : Math.ceil(end / 4) * 4, by: -1, stays },
  ]);
  edges.sort((a, b) => a.at - b.at);
  const out: Span[] = [];
  let [used, free, last] = [0, 0, 0];
  for (const { at, by, stays } of edges) {
    if (!used && free && at > last) {
      const before = out.at(-1);
      if (before?.[1] === last) out[out.length - 1] = [before[0], at];
      else out.push([last, at]);
    }
    if (stays) used += by;
    else free += by;
    last = at;
  }
  return out
    .map(([start, end]): Span => [Math.ceil(start / 4) * 4, Math.floor(end / 4) * 4])
    .filter(([start, end]) => end > start);
}

/**
 * Takes the nodes in `gone` out of `json`, which nothing points at any more, and with them what only
 * they used. `before` is the JSON from before the changes. Gives the data that is left.
 */
export function compact(
  before: Json,
  json: Json,
  gone: ReadonlySet<number>,
  bin: Bytes | undefined,
): Bytes | undefined {
  const count = (from: Json, kind: Kind): number[] => [...(from[kind] ?? []).keys()];
  const old = used(before);
  const stays = follow(
    json,
    kinds((kind) => {
      const own = (i: number) => (kind === "nodes" ? !gone.has(i) : !old[kind].has(i));
      const all = count(kind === "nodes" ? json : before, kind);
      return new Set(all.filter(own));
    }),
  );
  const cuts = bin && json.buffers?.[0] && !json.buffers[0].uri ? unused(before, stays) : [];
  // Where a cut starts, and how much is gone after it
  const ends: number[] = [];
  for (const [start, end] of cuts) ends.push((ends.at(-1) ?? 0) + end - start);
  const moved = (at: number) => {
    let [low, high] = [0, cuts.length];
    while (low < high) {
      const middle = (low + high) >> 1;
      if ((cuts[middle]?.[0] ?? 0) < at) low = middle + 1;
      else high = middle;
    }
    const [, end = 0] = cuts[low - 1] ?? [];
    return at - (ends[low - 1] ?? 0) + Math.max(0, end - at);
  };
  const put = (o: Json, key: string, value: number) => {
    if ((o[key] ?? 0) !== value) o[key] = value;
  };
  const views: Json[] = json.bufferViews ?? [];
  for (const i of cuts.length ? stays.accessors : []) {
    const a = json.accessors[i];
    const view = views[a?.bufferView];
    if (view?.buffer !== 0) continue;
    const start = view.byteOffset ?? 0;
    put(a, "byteOffset", moved(start + (a.byteOffset ?? 0)) - moved(start));
  }
  for (const v of cuts.length ? [...stays.bufferViews].flatMap((i) => placesOf(views[i])) : []) {
    const start = v.byteOffset ?? 0;
    const end = moved(start + v.byteLength);
    put(v, "byteOffset", moved(start));
    put(v, "byteLength", end - moved(start));
  }

  const numbers = kinds((kind) => {
    const left = count(json, kind).filter((i) => stays[kind].has(i));
    if (json[kind]) json[kind] = json[kind].filter((_: Json, i: number) => stays[kind].has(i));
    if (!left.length) delete json[kind];
    return new Map(left.map((from, to) => [from, to]));
  });
  for (const kind of ["scenes", "animations", ...KINDS]) {
    for (const e of json[kind] ?? []) {
      refs(kind, e, (holder, key, to) => {
        const now = numbers[to].get(holder[key]);
        if (now !== undefined) holder[key] = now;
      });
    }
  }
  if (!bin || !cuts.length) return bin;
  const size = json.buffers[0].byteLength;
  json.buffers[0].byteLength = moved(size);
  const out = new Uint8Array(moved(bin.length));
  let from = 0;
  for (const [start, end] of [...cuts, [bin.length, bin.length] as const]) {
    out.set(bin.subarray(from, start), moved(from));
    from = end;
  }
  return out;
}
