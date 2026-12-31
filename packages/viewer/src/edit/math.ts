// Vectors, quaternions (x, y, z, w) and 4 x 4 matrices (column by column), as in glTF. Only what
// moving things needs.
export type Vec = readonly [number, number, number];
export type Quat = readonly [number, number, number, number];
export type Mat = ArrayLike<number>;

/** For a file. The renderer has 32 bits, which hold less than these digits. */
export const short = (v: readonly number[]): number[] => v.map((x) => Number(x.toPrecision(9)));

export const add = (a: Vec, b: Vec): Vec => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
export const sub = (a: Vec, b: Vec): Vec => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
export const mul = (a: Vec, k: number): Vec => [a[0] * k, a[1] * k, a[2] * k];
export const dot = (a: Vec, b: Vec): number => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const cross = (a: Vec, b: Vec): Vec => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];
export const norm = (a: Vec): Vec => mul(a, 1 / (Math.hypot(...a) || 1));

/** Turns around an axis of length 1, in radians */
export const turn = (axis: Vec, angle: number): Quat => {
  const [x, y, z] = mul(axis, Math.sin(angle / 2));
  return [x, y, z, Math.cos(angle / 2)];
};
/** Of length 1. All zeros are no turn, as in the renderer. */
export const unit = (q: Quat): Quat => {
  const k = 1 / Math.hypot(...q);
  if (!Number.isFinite(k)) return [0, 0, 0, 1];
  return [q[0] * k, q[1] * k, q[2] * k, q[3] * k];
};
const rotate = ([x, y, z, w]: Quat, v: Vec): Vec => {
  const t = mul(cross([x, y, z], v), 2);
  return add(add(v, mul(t, w)), cross([x, y, z], t));
};

/**
 * Turns and scales, the same on every axis, and then moves. An edit is never more than this: with
 * the translation, rotation and scale of a node it always makes another set of them.
 */
export interface Motion {
  readonly move: Vec;
  readonly turn: Quat;
  readonly scale: number;
}

export const STILL: Motion = { move: [0, 0, 0], turn: [0, 0, 0, 1], scale: 1 };

export const apply = (m: Motion, p: Vec): Vec => add(rotate(m.turn, mul(p, m.scale)), m.move);

/** First `b`, then `a` */
export function join(a: Motion, b: Motion): Motion {
  const [ax, ay, az, aw] = a.turn;
  const [bx, by, bz, bw] = b.turn;
  return {
    move: apply(a, b.move),
    turn: unit([
      aw * bx + ax * bw + ay * bz - az * by,
      aw * by - ax * bz + ay * bw + az * bx,
      aw * bz + ax * by - ay * bx + az * bw,
      aw * bw - ax * bx - ay * by - az * bz,
    ]),
    scale: a.scale * b.scale,
  };
}

/** What a hand does to a part, in the space of the scene */
export interface Change {
  /** Turning and scaling leave this point where it is. */
  at: Vec;
  by?: Vec;
  /** Of length 1 */
  axis?: Vec;
  /** In radians */
  angle?: number;
  scale?: number;
}

export function motion({ at, by = [0, 0, 0], axis = [0, 1, 0], angle = 0, scale = 1 }: Change) {
  const m: Motion = { move: [0, 0, 0], turn: turn(axis, angle), scale };
  return { ...m, move: add(sub(at, apply(m, at)), by) };
}

/**
 * The same change inside a node whose matrix to the scene is `world`. The point, the axis and the
 * way are taken there first, and the turn happens there. To put the change itself between the
 * matrix and its inverse would skew the parts in nodes that are scaled unevenly, and a file cannot
 * hold that. `undefined` when the node squeezes everything flat.
 */
export function inside(world: Mat, change: Change): Motion | undefined {
  const back = invert(world);
  if (!back) return undefined;
  const { at, by = [0, 0, 0], axis = [0, 1, 0], angle = 0, scale = 1 } = change;
  // In a mirrored space, everything turns the other way.
  const way = determinant(world) < 0 ? -1 : 1;
  return motion({
    ...{ at: point(back, at), by: direction(back, by), axis: norm(direction(back, axis)) },
    ...{ angle: angle * way, scale },
  });
}

const column = (m: Mat, i: number): Vec => [m[i * 4] ?? 0, m[i * 4 + 1] ?? 0, m[i * 4 + 2] ?? 0];

export const direction = (m: Mat, v: Vec): Vec =>
  add(add(mul(column(m, 0), v[0]), mul(column(m, 1), v[1])), mul(column(m, 2), v[2]));
export const point = (m: Mat, p: Vec): Vec => add(direction(m, p), column(m, 3));

const determinant = (m: Mat) => dot(column(m, 0), cross(column(m, 1), column(m, 2)));

/** Of a matrix whose last row is 0 0 0 1. `undefined` when there is none. */
export function invert(m: Mat): number[] | undefined {
  const [a, b, c, t] = [column(m, 0), column(m, 1), column(m, 2), column(m, 3)];
  const k = 1 / determinant(m);
  if (!Number.isFinite(k)) return undefined;
  const [x, y, z] = [mul(cross(b, c), k), mul(cross(c, a), k), mul(cross(a, b), k)];
  return [
    ...[x[0], y[0], z[0], 0],
    ...[x[1], y[1], z[1], 0],
    ...[x[2], y[2], z[2], 0],
    ...[-dot(x, t), -dot(y, t), -dot(z, t), 1],
  ];
}

export function toMatrix(m: Motion): number[] {
  const x = rotate(m.turn, [m.scale, 0, 0]);
  const y = rotate(m.turn, [0, m.scale, 0]);
  const z = rotate(m.turn, [0, 0, m.scale]);
  return [...x, 0, ...y, 0, ...z, 0, ...m.move, 1];
}

export function multiply(a: Mat, b: Mat): number[] {
  const columns = [0, 1, 2].map((i) => [...direction(a, column(b, i)), 0]);
  return [...columns.flat(), ...point(a, column(b, 3)), 1];
}
