// Moves, paints and deletes the parts of the model that a viewer shows, takes that back, and saves
// it as a GLB. Like the viewer, it has no buttons and no sentences.

import type { WebViewer } from "../../pkg/miru3d_web.js";
import { HOST, type Host } from "../host.ts";
import type { Viewer } from "../viewer.ts";
import { Document, type Edits, keyOf, NONE, NOTHING, type Paint, paintOf } from "./document.ts";
import { EditError } from "./error.ts";
import { type Look, lookOf, numbers } from "./look.ts";
import {
  add,
  apply,
  type Change,
  inside,
  invert,
  join,
  type Motion,
  motion,
  mul,
  point,
  STILL,
  sub,
  toMatrix,
  type Vec,
} from "./math.ts";

export { EditError, type EditErrorCode } from "./error.ts";
export type { Look } from "./look.ts";
export { add, type Change, cross, dot, mul, norm, sub, type Vec } from "./math.ts";

/** How many steps can be taken back */
const STEPS = 200;
/** Of the line around the selected parts */
const COLOR = 0xff8c1a;

/** The lowest numbers on every axis, and the highest */
export type Box = readonly [min: Vec, max: Vec];
const NOWHERE: Box = [
  [0, 0, 0],
  [0, 0, 0],
];

export interface Part {
  /** The index of the node in the file */
  node: number;
  /** "" when the file has none */
  name: string;
}

/** A material of what is selected */
export interface Material {
  /** Its index in the file, or -1 for surfaces without one */
  index: number;
  /** "" when the file has none */
  name: string;
  /** What it looks like now. When the parts differ, this is the first one. */
  look: Look;
  /** How many of the selected parts have it */
  selected: number;
  /** How many parts of the whole model have it */
  users: number;
}

/** `change` comes after everything that is selected, edited, taken back or marked as saved. */
export interface EditorEvents {
  change: Event;
}

export interface Editor {
  addEventListener<K extends keyof EditorEvents>(
    type: K,
    listener: (event: EditorEvents[K]) => void,
    options?: AddEventListenerOptions | boolean,
  ): void;
  removeEventListener<K extends keyof EditorEvents>(
    type: K,
    listener: (event: EditorEvents[K]) => void,
    options?: EventListenerOptions | boolean,
  ): void;
}

const editors = new WeakMap<Host, Editor>();

/**
 * An editor of the model that is shown now. It is `closed` after another model was shown, after
 * another editor was started (of two that start at once, the one that is there last stays), and
 * after `dispose`. Rejects with an `EditError` when there is no
 * model (also when another one was opened in the meantime), or when it cannot be edited.
 */
export async function startEditor(viewer: Viewer): Promise<Editor> {
  const host = viewer[HOST];
  if (!host) throw new EditError("no-model", "the viewer shows no model");
  if (viewer.info?.splats) throw new EditError("splats", "Gaussian splats cannot be edited");
  const file = await Document.open(host.files);
  editors.get(host)?.dispose();
  // After the listeners of the editor before: they may have opened another model.
  if (viewer[HOST] !== host) throw new EditError("no-model", "another model was opened");
  const editor = new Editor(viewer, host, file);
  editors.set(host, editor);
  return editor;
}

// biome-ignore lint/suspicious/noUnsafeDeclarationMerging: it only gives the events their types
export class Editor extends EventTarget {
  readonly #viewer: Viewer;
  readonly #canvas: HTMLCanvasElement;
  readonly #host: Host;
  readonly #file: Document;
  #disposed = false;
  #steps: readonly Edits[] = [NOTHING];
  #at = 0;
  #saved = NOTHING;
  readonly #given = new WeakMap<Blob, Edits>();
  /** What the renderer has */
  #sent = NOTHING;
  #selected: readonly number[] = [];
  /** The corners of what would move, and the moment of the animation when they were there */
  #box: Box = NOWHERE;
  #moment = "";
  /** The middle of what would move, in the space of a node that moves with it */
  #middle: { at: Vec; node?: number } = { at: [0, 0, 0] };
  /** While something is pulled: what moves, where its parents were, and what was done so far */
  #pull:
    | {
        moving: readonly number[];
        parents: Map<number, ArrayLike<number>>;
        middle: Vec;
        done: Motion;
      }
    | undefined;

  constructor(viewer: Viewer, host: Host, file: Document) {
    super();
    this.#viewer = viewer;
    this.#canvas = viewer.canvas;
    this.#host = host;
    this.#file = file;
    host.onRebuilt = () => {
      // The renderer is new and has nothing of the edits.
      this.#sent = NOTHING;
      this.#send(this.#state);
      this.#host.pose();
      this.#mark();
      // It could not be measured while there was no renderer.
      this.#measure();
    };
    this.#measure();
  }

  /**
   * Whether this editor is over: `select`, the edits, `undo` and `redo` do nothing then. What was
   * edited can still be had with `toGlb`. When another model was shown, `selected` stays as it
   * was, and there is no `change`.
   */
  get closed(): boolean {
    return this.#disposed || this.#viewer[HOST] !== this.#host;
  }
  /**
   * Ends the editing: the viewer shows the model as it was opened, with nothing selected. To keep
   * the edits, load what `toGlb` gives.
   */
  dispose(): void {
    if (this.closed) return;
    this.#pull = undefined;
    this.#selected = [];
    this.#send(NOTHING);
    this.#mark();
    this.#host.onRebuilt = undefined;
    this.#disposed = true;
    this.#changed();
  }

  /**
   * Images that `toGlb` leaves in their own files: they were found by their name only
   * (`info.elsewhere`), and no surface has them.
   */
  get leftOut(): readonly string[] {
    return this.#file.leftOut;
  }

  /** Everything with a shape that was not deleted */
  get parts(): Part[] {
    return this.#left(this.#file.shapes).map((n) => this.#part(n));
  }
  /** The indices of parts and groups. Without any, edits are for the whole model. */
  get selected(): readonly number[] {
    return this.#selected;
  }
  select(nodes: number | readonly number[] = []): void {
    if (this.closed) return;
    this.cancel();
    this.#selected = [...new Set([nodes].flat())];
    this.#mark();
    this.#measure();
    this.#changed();
  }
  /** Selects a part as well, or not any more. Of a selected group, the others stay selected. */
  toggle(node: number): void {
    const others = this.#selected.filter((n) => n !== node);
    const group = others.find((n) => this.#file.isBelow(node, new Set([n])));
    if (others.length < this.#selected.length) this.select(others);
    else if (group === undefined) this.select([...others, node]);
    else {
      const rest = this.#left(this.#file.shapesBelow(group)).filter((n) => n !== node);
      // A part goes with the part that it hangs on, so it cannot be left out.
      if (this.#file.isBelow(node, new Set(rest))) this.select([...others, node]);
      else this.select(others.flatMap((n) => (n === group ? rest : n)));
    }
  }
  /** The parts that are selected, on their own or in a group */
  get selectedParts(): Part[] {
    return this.#left(this.#shapes()).map((n) => this.#part(n));
  }
  /** The node of the part that is seen at a point, in CSS pixels from the corner of the canvas */
  pick(x: number, y: number): number | undefined {
    if (this.closed || !this.#host.ready) return undefined;
    const { width, clientWidth, height, clientHeight } = this.#canvas;
    const at = [(x * width) / clientWidth, (y * height) / clientHeight] as const;
    return this.#host.run((core) => core.pick(...at));
  }
  /**
   * The groups with a name that the selected part is in, from the outside, and the part itself.
   * Empty when more than one is selected.
   */
  get path(): Part[] {
    const out: Part[] = [];
    const [node, ...others] = this.#selected;
    if (others.length) return out;
    for (let n = node; n !== undefined; n = this.#file.parents[n]) {
      const part = this.#part(n);
      if (part.name || n === node) out.unshift(part);
    }
    return out;
  }
  /** Whether bones move the selected parts, and with them everything else on them */
  get onBones(): boolean {
    const selected = new Set(this.#selected);
    return selected.size > 0 && this.#moving().some((n) => !selected.has(n));
  }
  /** The middle of what would move, where it is now */
  get middle(): Vec {
    if (this.#pull) return apply(this.#pull.done, this.#pull.middle);
    const { at, node } = this.#middle;
    const there = node !== undefined && this.#host.ready;
    const world = there ? this.#host.run((core) => core.world(node)) : [];
    return world.length ? point(world, at) : at;
  }

  /**
   * The corners of what would move, at this moment of the animation. While something is pulled,
   * this is where it was before.
   */
  get box(): Box {
    if (!this.#pull && this.#moment !== this.#now) this.#measure();
    return this.#box;
  }

  /** Shows a change of the selected parts, from where they were, until `move` or `cancel`. */
  preview(change: Change): void {
    if (this.closed || !this.#host.ready) return;
    // Only one of the two is shown: the other one would stay behind, half done.
    if (!this.#pull && this.#sent !== this.#state) this.#send(this.#state);
    if (!this.#pull && this.#moment !== this.#now) this.#measure();
    const { middle } = this;
    this.#pull ??= { moving: this.#moving(), parents: new Map(), middle, done: STILL };
    this.#pull.done = motion(change);
    this.#send(this.#changedBy(change));
  }
  /** Drops what `preview` and `previewPaint` show. */
  cancel(): void {
    this.#pull = undefined;
    if (!this.#disposed && this.#sent !== this.#state) this.#send(this.#state);
  }
  /** Changes the selected parts, or without any the whole model. This is one step to take back. */
  move(change: Change): void {
    const { by = [0, 0, 0], angle = 0, scale = 1 } = change;
    if (this.closed) return;
    if (!this.#host.ready || (!Math.hypot(...by) && !angle && scale === 1)) {
      this.cancel();
      return;
    }
    const next = this.#changedBy(change);
    this.#pull = undefined;
    this.#push(next);
  }

  /** Deletes the selected parts, with everything in them. */
  remove(): void {
    const nodes = this.#selected;
    if (!nodes.length || !this.#host.ready) return;
    this.cancel();
    this.#selected = [];
    this.#push({ ...this.#state, removed: new Set([...this.#state.removed, ...nodes]) });
    this.#mark();
  }

  /** What the selected parts are made of. Nothing for points, and while nothing is selected. */
  get materials(): Material[] {
    const chosen = this.#left(this.#shapes());
    const count = (nodes: readonly number[]) => {
      const out = new Map<number, number>();
      for (const m of nodes.flatMap((n) => this.#file.materials(n))) {
        out.set(m, (out.get(m) ?? 0) + 1);
      }
      return out;
    };
    const users = count(this.#left(this.#file.shapes));
    return [...count(chosen)].map(([index, selected]) => ({
      ...{ index, selected, users: users.get(index) ?? 0 },
      name: String(this.#file.json.materials?.[index]?.name ?? ""),
      look: this.#lookOf(index, this.#painted(index)[0] ?? 0),
    }));
  }
  /** Shows other values of a material without a step. `paint` keeps them, `cancel` does not. */
  previewPaint(material: number, look: Partial<Look>, all = false): void {
    if (this.closed || !this.#host.ready) return;
    this.#pull = undefined;
    this.#send(this.#paintedWith(material, look, all));
  }
  /**
   * Changes some values of a material, on the selected parts or on `all` with this material. Those
   * lose what they had of their own of these values. This is one step to take back.
   */
  paint(material: number, look: Partial<Look>, all = false): void {
    if (this.closed) return;
    const nodes = all ? this.#file.shapes : this.#painted(material);
    const same = this.#left(nodes).every((n) => {
      const now = this.#lookOf(material, n);
      const has = this.#file.materials(n).includes(material);
      return !has || keyOf({ ...now, ...look }) === keyOf(now);
    });
    if (this.#host.ready && !same) {
      this.#push(this.#paintedWith(material, look, all));
      return;
    }
    this.cancel();
    // Whoever shows the value has to show the one from before again.
    if (!this.#host.ready) this.#changed();
  }

  get canUndo(): boolean {
    return this.#at > 0;
  }
  get canRedo(): boolean {
    return this.#at < this.#steps.length - 1;
  }
  undo(): void {
    this.#go(-1);
  }
  redo(): void {
    this.#go(1);
  }
  /** Whether there is something that is not in the last file */
  get unsaved(): boolean {
    return this.#state !== this.#saved;
  }
  /** The width, height and depth of the whole model as it is now. Zeros while there is no GPU. */
  get size(): Vec {
    const [min, max] = this.#boxOf();
    return sub(max, min);
  }
  /**
   * The model as a GLB: the file that was opened, with only the edited things changed. It changes
   * nothing: once the GLB is in a file, tell so with `markSaved`.
   *
   * A GLB is in meters. For a model without a unit, `metersPerUnit` says how long its 1 is:
   * 0.001 for a model in millimeters. Throws an `EditError` with the code `too-large` when it does
   * not fit in a GLB, and `no-parts` when no part is left.
   */
  toGlb(options: { metersPerUnit?: number } = {}): Blob {
    const { metersPerUnit = 1 } = options;
    if (!(metersPerUnit > 0 && metersPerUnit < Infinity)) {
      throw new RangeError("metersPerUnit has to be a number above 0");
    }
    if (!this.parts.length) throw new EditError("no-parts", "there are no parts left to save");
    const state = this.#state;
    const moves = new Map(state.moves);
    if (metersPerUnit !== 1) {
      const resized = motion({ at: [0, 0, 0], scale: metersPerUnit });
      for (const n of this.#file.roots) moves.set(n, join(resized, moves.get(n) ?? STILL));
    }
    const glb = this.#file.save({ ...state, moves });
    this.#given.set(glb, state);
    return glb;
  }
  /**
   * Tells that a GLB from `toGlb` was written to a file. What was edited after that GLB was made
   * still counts as unsaved.
   */
  markSaved(glb: Blob): void {
    const state = this.#given.get(glb);
    if (!state) throw new TypeError("this is not a GLB that toGlb gave");
    this.#saved = state;
    this.#changed();
  }

  get #state(): Edits {
    return this.#steps[this.#at] ?? NOTHING;
  }
  /** Everything with a shape that is selected */
  #shapes(): readonly number[] {
    return [...new Set(this.#selected.flatMap((n) => this.#file.shapesBelow(n)))];
  }
  /** Those that were not deleted */
  #left(nodes: readonly number[]): readonly number[] {
    const { removed } = this.#state;
    if (!removed.size) return nodes;
    const out = this.#file.allBelow(removed);
    return nodes.filter((n) => !out.has(n));
  }
  /** The selected parts with a material */
  #painted(material: number): readonly number[] {
    return this.#left(this.#shapes()).filter((n) => this.#file.materials(n).includes(material));
  }
  #lookOf(material: number, node: number): Look {
    const paint = paintOf(this.#state.paints.get(material), node);
    return { ...lookOf(this.#file.json.materials?.[material]), ...paint };
  }
  #paintedWith(material: number, look: Partial<Look>, all: boolean): Edits {
    const before = this.#state.paints.get(material);
    const own = new Map(before?.own);
    if (all) {
      for (const [n, paint] of own) {
        const left = Object.entries(paint).filter(([name]) => !(name in look));
        own.set(n, Object.fromEntries(left));
      }
    } else for (const n of this.#painted(material)) own.set(n, { ...own.get(n), ...look });
    const paint: Paint = { all: all ? { ...before?.all, ...look } : { ...before?.all }, own };
    return { ...this.#state, paints: new Map(this.#state.paints).set(material, paint) };
  }
  #push(next: Edits): void {
    if (this.closed) return;
    this.#steps = [...this.#steps.slice(0, this.#at + 1), next].slice(-1 - STEPS);
    this.#at = this.#steps.length - 1;
    this.#pull = undefined;
    this.#send(next);
    this.#measure();
    this.#changed();
  }
  #part(node: number): Part {
    return { node, name: this.#file.name(node) };
  }
  #changed(): void {
    this.dispatchEvent(new Event("change"));
  }
  #go(by: number): void {
    if (this.closed) return;
    this.cancel();
    if (!this.#steps[this.#at + by]) return;
    this.#at += by;
    const still = this.#selected.filter((n) => this.#left(this.#file.shapesBelow(n)).length);
    if (still.length < this.#selected.length) {
      this.#selected = still;
      this.#mark();
    }
    this.#send(this.#state);
    this.#measure();
    this.#changed();
  }
  #moving(): readonly number[] {
    if (!this.#selected.length) return this.#file.roots;
    const gone = this.#file.allBelow(this.#state.removed);
    const all = new Set(this.#selected.flatMap((n) => this.#file.movable(n, gone)));
    // What is in something that moves goes with it, and would move twice.
    return [...all].filter((n) => !this.#file.isBelow(n, all));
  }
  #changedBy(change: Change): Edits {
    const moves = new Map(this.#state.moves);
    const parents = this.#pull?.parents ?? new Map<number, ArrayLike<number>>();
    for (const n of this.#pull?.moving ?? this.#moving()) {
      const parent = this.#file.parents[n];
      if (parent !== undefined && !parents.has(parent)) {
        parents.set(
          parent,
          this.#host.run((core) => core.world(parent)),
        );
      }
      const world = parents.get(parent ?? -1);
      const own = world ? inside(world, change) : motion(change);
      if (own) moves.set(n, join(own, moves.get(n) ?? STILL));
    }
    return { ...this.#state, moves };
  }
  /** Tells the renderer only what is different. */
  #send(next: Edits): void {
    if (!this.#host.ready) return;
    this.#host.run((core) => this.#tell(core, next));
  }
  #tell(core: WebViewer, next: Edits): void {
    const before = this.#sent;
    this.#sent = next;
    const changed = <T>(a: ReadonlyMap<number, T>, b: ReadonlyMap<number, T>) =>
      [...new Set([...a.keys(), ...b.keys()])].filter((key) => a.get(key) !== b.get(key));
    if (next.removed !== before.removed) {
      core.hide(new Uint32Array(this.#file.allBelow(next.removed)));
    }
    for (const material of changed(before.paints, next.paints)) {
      const [old, now] = [before.paints.get(material), next.paints.get(material)];
      const groups = new Map<string, { look: Partial<Look>; nodes: number[] }>();
      for (const n of this.#file.shapes) {
        if (!this.#file.materials(n, true).includes(material)) continue;
        const look = paintOf(now, n);
        const key = keyOf(look);
        if (key === keyOf(paintOf(old, n))) continue;
        const group = groups.get(key) ?? { look, nodes: [] };
        groups.set(key, group);
        group.nodes.push(n);
      }
      const index = material === NONE ? undefined : material;
      for (const { look, nodes } of groups.values()) {
        core.paint(new Uint32Array(nodes), index, numbers(look));
      }
    }
    const nodes = changed(before.moves, next.moves);
    if (nodes.length) {
      const matrices = nodes.flatMap((n) => toMatrix(next.moves.get(n) ?? STILL));
      core.set_moves(new Uint32Array(nodes), new Float32Array(matrices));
    }
    // This also gives back the size of the model, which the camera measured without what was hidden.
    if (nodes.length || next.removed !== before.removed) this.#host.pose();
    else this.#host.requestRender();
  }
  #mark(): void {
    if (!this.#host.ready) return;
    const ratio = this.#canvas.width / (this.#canvas.clientWidth || 1);
    const width = Math.max(1, Math.round(1.5 * ratio));
    this.#host.run((core) => core.choose(new Uint32Array(this.#shapes()), COLOR, width));
    this.#host.requestRender();
  }
  /** Zeros when nothing is there, and while there is no GPU */
  #boxOf(nodes?: readonly number[]): Box {
    if (!this.#host.ready) return NOWHERE;
    const found = this.#host.run((core) => core.box_of(nodes && new Uint32Array(nodes)));
    const [x = 0, y = 0, z = 0, X = 0, Y = 0, Z = 0] = found;
    return [
      [x, y, z],
      [X, Y, Z],
    ];
  }
  /** The moment of the animation */
  get #now(): string {
    return `${this.#viewer.animation} ${this.#viewer.time}`;
  }
  #measure(): void {
    if (!this.#host.ready) return;
    this.#moment = this.#now;
    this.#box = this.#boxOf(this.#selected.length ? this.#shapes() : undefined);
    const at = mul(add(...this.#box), 0.5);
    const node = this.#moving()[0];
    const world = node === undefined ? undefined : this.#host.run((core) => core.world(node));
    const back = world && invert(world);
    this.#middle = back && node !== undefined ? { at: point(back, at), node } : { at };
  }
}
