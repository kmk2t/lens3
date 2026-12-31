import { expect, test } from "vitest";
import {
  apply,
  type Change,
  inside,
  invert,
  join,
  type Mat,
  motion,
  multiply,
  point,
  toMatrix,
  turn,
  type Vec,
} from "./math.ts";

const near = (a: ArrayLike<number>, b: ArrayLike<number>) => {
  expect(a.length).toBe(b.length);
  Array.from(a).forEach((v, i) => {
    expect(v).toBeCloseTo(b[i] ?? Number.NaN, 9);
  });
};
const change: Change = {
  at: [1, 2, 3],
  by: [0.5, 0, -1],
  axis: [0, 1, 0],
  angle: 0.7,
  scale: 1.5,
};

test("a change leaves its point where it is, but for the way it goes", () => {
  near(apply(motion(change), change.at), [1.5, 2, 2]);
});

test("two motions after each other are one", () => {
  const [a, b] = [motion(change), motion({ at: [0, 1, 0], axis: [1, 0, 0], angle: 2, scale: 0.5 })];
  const p: Vec = [3, -1, 2];
  near(apply(join(a, b), p), apply(a, apply(b, p)));
  near(toMatrix(join(a, b)), multiply(toMatrix(a), toMatrix(b)));
});

test("there and back is nowhere", () => {
  const m = toMatrix(motion(change));
  near(multiply(m, invert(m) ?? []), [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]);
  expect(invert([1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1])).toBeUndefined();
});

const scaled = (x: number, y: number, z: number): Mat => [
  ...[x, 0, 0, 0],
  ...[0, y, 0, 0],
  ...[0, 0, z, 0],
  ...[4, 5, 6, 1],
];

test("a change inside an evenly scaled or mirrored node looks the same", () => {
  for (const world of [
    toMatrix({ move: [1, 0, 2], turn: turn([0, 0, 1], 1), scale: 3 }),
    scaled(-2, 2, 2),
  ]) {
    const m = inside(world, change);
    expect(m).toBeDefined();
    if (!m) continue;
    for (const p of [
      [0, 0, 0],
      [1, 2, 3],
      [-1, 4, 2],
    ] as Vec[]) {
      near(point(world, apply(m, p)), apply(motion(change), point(world, p)));
    }
  }
});

test("in a node that is scaled unevenly, the point stays and the way is right", () => {
  const world = scaled(1, 3, 0.5);
  const at = point(invert(world) ?? [], change.at);
  const m = inside(world, change);
  near(point(world, apply(m ?? motion(change), at)), [1.5, 2, 2]);
  expect(inside(scaled(1, 0, 1), change)).toBeUndefined();
});
