import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";
import { HOST, type Host } from "../host.ts";
import type { Viewer } from "../index.ts";
import { startEditor } from "./index.ts";

const file = new Uint8Array(
  readFileSync(join(import.meta.dirname, "../../../../fixtures/chair.glb")),
);

/** A viewer that only writes down what it is told. Every node is at the middle. */
async function start() {
  const sent: number[][] = [];
  const hidden: number[][] = [];
  const painted: [nodes: number[], material: number | undefined, values: number[]][] = [];
  const core = {
    world: () => new Float32Array([1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]),
    box_of: () => new Float32Array([-1, 0, -1, 1, 2, 1]),
    choose: () => {},
    set_moves: (nodes: Uint32Array) => sent.push([...nodes]),
    hide: (nodes: Uint32Array) => hidden.push([...nodes]),
    paint: (nodes: Uint32Array, material: number | undefined, values: Float32Array) =>
      painted.push([[...nodes], material, [...values]]),
  };
  const host = {
    ...{ files: { read: async () => file }, ready: true },
    run: <T>(work: (to: typeof core) => T) => work(core),
    ...{ pose: () => {}, requestRender: () => {}, onRebuilt: undefined },
  } as unknown as Host & { ready: boolean };
  const canvas = { width: 100, height: 100, clientWidth: 100, clientHeight: 100 };
  const viewer = { canvas, info: {}, time: 0, [HOST]: host };
  const editor = await startEditor(viewer as unknown as Viewer);
  return { editor, sent, hidden, painted, host, viewer, core };
}
const right = (x: number) => ({ at: [0, 1, 0], by: [x, 0, 0] }) as const;

test("a pull is one step, and can be dropped", async () => {
  const { editor, sent } = await start();
  editor.select(2);
  expect(editor.middle).toEqual([0, 1, 0]);
  editor.preview(right(1));
  editor.preview(right(2));
  expect(editor.middle).toEqual([2, 1, 0]);
  editor.cancel();
  expect([editor.middle, editor.canUndo, editor.unsaved]).toEqual([[0, 1, 0], false, false]);
  editor.preview(right(1));
  editor.move(right(3));
  expect([editor.canUndo, editor.unsaved]).toEqual([true, true]);
  editor.undo();
  expect([editor.canUndo, editor.canRedo, editor.unsaved]).toEqual([false, true, false]);
  expect(sent).toEqual([[2], [2], [2], [2], [2], [2]]);
});

test("nothing moved is no step", async () => {
  const { editor } = await start();
  editor.move({ at: [0, 0, 0] });
  editor.preview(right(1));
  editor.move(right(0));
  expect(editor.canUndo).toBe(false);
});

test("takes back 200 steps, and forgets what was undone", async () => {
  const { editor } = await start();
  for (let i = 0; i < 205; i++) editor.move(right(1));
  let count = 0;
  for (; editor.canUndo; count++) editor.undo();
  expect(count).toBe(200);
  // The first five cannot be taken back any more.
  expect(editor.unsaved).toBe(true);
  editor.redo();
  editor.move(right(1));
  expect(editor.canRedo).toBe(false);
});

test("knows whether everything is in the last file", async () => {
  const { editor } = await start();
  editor.move(right(1));
  const glb = editor.toGlb();
  expect(editor.unsaved).toBe(true);
  // What is done while the file is written is not in it.
  editor.move(right(1));
  const later = editor.toGlb();
  editor.markSaved(glb);
  expect(editor.unsaved).toBe(true);
  editor.undo();
  expect(editor.unsaved).toBe(false);
  editor.undo();
  expect(editor.unsaved).toBe(true);
  editor.redo();
  expect(editor.unsaved).toBe(false);
  editor.redo();
  editor.markSaved(later);
  expect(editor.unsaved).toBe(false);
  expect(() => editor.markSaved(new Blob())).toThrow(TypeError);
});

test("sends the edits again to a new renderer, and nothing to one that is gone", async () => {
  const { editor, sent, host } = await start();
  editor.select(2);
  editor.move(right(1));
  host.ready = false;
  editor.move(right(1));
  editor.undo();
  sent.length = 0;
  host.ready = true;
  host.onRebuilt?.();
  // The undo was wanted, so nothing is left to send.
  expect(sent).toEqual([]);
  editor.redo();
  expect(sent).toEqual([[2]]);
});

test("the path has the groups with a name", async () => {
  const { editor } = await start();
  editor.select(9);
  expect(editor.path.map((p) => p.name)).toEqual(["Furniture", "Squeezed", "Crate"]);
  editor.select(11);
  expect(editor.path).toEqual([
    { node: 0, name: "Furniture" },
    { node: 11, name: "" },
  ]);
});

test("several parts move, are painted and deleted in one step", async () => {
  const { editor, sent, painted, hidden } = await start();
  editor.select(4);
  editor.toggle(5);
  expect([editor.selected, editor.path]).toEqual([[4, 5], []]);
  expect(editor.selectedParts.map((p) => p.node)).toEqual([4, 5]);
  editor.preview(right(1));
  editor.move(right(1));
  expect(sent).toEqual([
    [4, 5],
    [4, 5],
  ]);
  editor.undo();
  expect([editor.canUndo, editor.selected]).toEqual([false, [4, 5]]);
  editor.paint(1, { metal: 1 });
  expect(painted.map(([nodes]) => nodes)).toEqual([[4, 5]]);
  editor.remove();
  expect([editor.selected, hidden.at(-1)]).toEqual([[], [4, 5]]);
  editor.undo();
  editor.select([4, 9]);
  // Only what is gone again is not selected any more.
  editor.redo();
  expect(editor.selected).toEqual([9]);
  editor.toggle(9);
  expect(editor.selected).toEqual([]);
});

test("a part in a selected group moves only once, and can be left out", async () => {
  const { editor, sent } = await start();
  // The chair, with six parts in it
  editor.select([4, 1]);
  expect(editor.selectedParts).toHaveLength(6);
  editor.move(right(1));
  expect(sent).toEqual([[1]]);
  editor.select(1);
  editor.toggle(4);
  expect(editor.selected).toEqual([2, 3, 5, 6, 7]);
  editor.toggle(4);
  expect(editor.selectedParts).toHaveLength(6);
});

test("the box is measured again when the animation went on", async () => {
  const { editor, core, viewer } = await start();
  expect(editor.box).toEqual([
    [-1, 0, -1],
    [1, 2, 1],
  ]);
  const later = [4, 4, 4, 6, 6, 6];
  Object.assign(core, { box_of: () => new Float32Array(later) });
  expect(editor.box[0]).toEqual([-1, 0, -1]);
  viewer.time = 1;
  expect(editor.box).toEqual([later.slice(0, 3), later.slice(3)]);
  expect(editor.middle).toEqual([5, 5, 5]);
});

test("a pull starts from where the animation is now", async () => {
  const { editor, core, viewer } = await start();
  editor.select(2);
  const later = [4, 4, 4, 6, 6, 6];
  Object.assign(core, { box_of: () => new Float32Array(later) });
  viewer.time = 1;
  editor.preview(right(1));
  expect(editor.box).toEqual([later.slice(0, 3), later.slice(3)]);
  expect(editor.middle).toEqual([6, 5, 5]);
});

test("paint ends a pull, and a pull ends what paint shows", async () => {
  const { editor, sent, painted } = await start();
  editor.select(4);
  editor.preview(right(2));
  editor.previewPaint(1, { metal: 1 });
  expect(editor.middle).toEqual([0, 1, 0]);
  editor.preview(right(2));
  expect(painted.at(-1)?.[2][4]).toBeNaN();
  editor.paint(1, { metal: 1 });
  expect([editor.middle, editor.canUndo]).toEqual([[0, 1, 0], true]);
  editor.undo();
  expect(editor.canUndo).toBe(false);
  expect(sent).toEqual([[4], [4], [4], [4]]);
});

test("finds the middle again after the GPU was away", async () => {
  const { editor, host, core } = await start();
  host.ready = false;
  editor.select(2);
  Object.assign(core, { box_of: () => new Float32Array([4, 4, 4, 6, 6, 6]) });
  host.ready = true;
  host.onRebuilt?.();
  expect(editor.middle).toEqual([5, 5, 5]);
});

test("saves in meters, and leaves the model as it is", async () => {
  const { editor, sent } = await start();
  expect(editor.size).toEqual([2, 2, 2]);
  editor.move(right(20));
  sent.length = 0;
  const glb = editor.toGlb({ metersPerUnit: 0.01 });
  const data = new Uint8Array(await glb.arrayBuffer());
  const length = new DataView(data.buffer).getUint32(12, true);
  const { nodes, scenes } = JSON.parse(new TextDecoder().decode(data.subarray(20, 20 + length)));
  const [root] = scenes[0].nodes;
  expect(nodes[root].scale).toEqual([0.01, 0.01, 0.01]);
  expect(nodes[root].translation[0]).toBeCloseTo(0.2);
  expect(sent).toEqual([]);
});

test("a deleted part is gone, and comes back", async () => {
  const { editor, hidden } = await start();
  editor.select(1);
  editor.remove();
  expect([editor.selected, editor.parts.length, editor.unsaved]).toEqual([[], 3, true]);
  expect(hidden).toEqual([[1, 2, 3, 4, 5, 6, 7]]);
  editor.undo();
  expect(hidden.at(-1)).toEqual([]);
  expect(editor.parts).toHaveLength(9);
  // What is deleted again cannot stay selected, and neither can something in it.
  editor.select(2);
  editor.redo();
  expect(editor.selected).toEqual([]);
  // Without a selection there is nothing to delete.
  editor.remove();
  expect(editor.canRedo).toBe(false);
  expect(editor.parts).toHaveLength(3);
});

test("saves nothing when no part is left", async () => {
  const { editor } = await start();
  editor.select(0);
  editor.remove();
  expect(editor.parts).toEqual([]);
  expect(() => editor.toGlb()).toThrow(expect.objectContaining({ code: "no-parts" }));
});

test("takes only a length as the unit", async () => {
  const { editor } = await start();
  for (const metersPerUnit of [0, -1, Number.NaN, Infinity]) {
    expect(() => editor.toGlb({ metersPerUnit })).toThrow(RangeError);
  }
});

test("knows who has a material", async () => {
  const { editor } = await start();
  expect(editor.materials).toEqual([]);
  const wood = { index: 1, name: "wood", look: expect.anything() };
  editor.select(4);
  expect(editor.materials).toEqual([{ ...wood, selected: 1, users: 5 }]);
  editor.remove();
  // The part in the other scene does not count.
  editor.select(1);
  expect(editor.materials).toEqual([
    { index: 0, name: "fabric", look: expect.anything(), selected: 2, users: 2 },
    { ...wood, selected: 3, users: 4 },
  ]);
});

test("paints one part, or all with the material, and takes it back", async () => {
  const { editor, painted } = await start();
  const metal = (node: number) => {
    editor.select(node);
    return editor.materials[0]?.look.metal;
  };
  editor.select(4);
  editor.previewPaint(1, { metal: 0.5 });
  editor.previewPaint(1, { metal: 1 });
  expect([editor.canUndo, editor.materials[0]?.look.metal]).toEqual([false, 0]);
  editor.paint(1, { metal: 1 });
  expect(painted.map(([nodes, material, values]) => [nodes, material, values[4]])).toEqual([
    [[4], 1, 0.5],
    [[4], 1, 1],
  ]);
  expect([metal(4), metal(5)]).toEqual([1, 0]);
  // The value for all is also for the part that had one of its own, and leaves its others.
  editor.select(4);
  editor.paint(1, { color: 0xff0000 });
  editor.select(5);
  editor.paint(1, { metal: 0.25 }, true);
  expect([metal(4), metal(5), metal(9)]).toEqual([0.25, 0.25, 0.25]);
  editor.select(4);
  expect(editor.materials[0]?.look.color).toBe(0xff0000);
  editor.undo();
  expect([metal(4), metal(5)]).toEqual([1, 0]);
  editor.undo();
  editor.undo();
  expect([metal(4), editor.unsaved]).toEqual([0, false]);
  // Everything is as in the file.
  expect(painted.at(-1)).toEqual([[4], 1, Array(7).fill(Number.NaN)]);
});

test("a value that is there already is no step", async () => {
  const { editor, painted } = await start();
  editor.select(4);
  editor.previewPaint(1, { metal: 1 });
  editor.paint(1, { metal: 0 });
  expect(editor.canUndo).toBe(false);
  expect(painted.at(-1)?.[2][4]).toBeNaN();
  // For all it is one, when a single part is different.
  editor.paint(1, { metal: 1 });
  editor.select(5);
  editor.paint(1, { metal: 0 }, true);
  editor.undo();
  expect(editor.canUndo).toBe(true);
});

test("shows the value from before when nothing can be painted", async () => {
  const { editor, host } = await start();
  editor.select(4);
  let changes = 0;
  editor.addEventListener("change", () => changes++);
  host.ready = false;
  editor.previewPaint(1, { metal: 1 });
  editor.paint(1, { metal: 1 });
  expect([changes, editor.canUndo, editor.materials[0]?.look.metal]).toEqual([1, false, 0]);
});

test("a group is not selected when all in it is gone again", async () => {
  const { editor } = await start();
  // The chair, with six parts in it
  const group = 1;
  for (const node of [2, 3, 4, 5, 6, 7]) {
    editor.select(node);
    editor.remove();
  }
  editor.undo();
  editor.select(group);
  editor.redo();
  expect(editor.selected).toEqual([]);
});

test("sends what was deleted and painted to a new renderer", async () => {
  const { editor, hidden, painted, host } = await start();
  editor.select(4);
  editor.paint(1, { metal: 1 });
  editor.remove();
  hidden.length = painted.length = 0;
  host.onRebuilt?.();
  expect([hidden, painted.map(([nodes]) => nodes)]).toEqual([[[4]], [[4]]]);
});
