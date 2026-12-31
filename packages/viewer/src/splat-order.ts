// The order in which splats are drawn: from the far ones to the near ones, by their distance to the
// camera. It is a radix sort in two rounds, which takes the same time for every view.

const BITS = 11;
const SLOTS = 1 << BITS;

export class Order {
  readonly #positions: Float32Array;
  readonly #parts: Uint16Array | undefined;
  readonly #distances: Float32Array<ArrayBuffer>;
  /** The same memory. The bits of positive floats are in the order of the floats. */
  readonly #keys: Uint32Array;
  readonly #half: Uint32Array;
  readonly #low = new Uint32Array(SLOTS);
  readonly #high = new Uint32Array(SLOTS);

  /** Three numbers for every splat, and the part that it belongs to when there is more than one */
  constructor(positions: Float32Array, parts?: Uint16Array) {
    this.#positions = positions;
    this.#parts = parts;
    this.#distances = new Float32Array(positions.length / 3);
    this.#keys = new Uint32Array(this.#distances.buffer);
    this.#half = new Uint32Array(positions.length / 3);
  }

  /** `places` has a matrix for every part, from its splats to the scene, column by column. */
  sort(eye: readonly number[], places: Float32Array, out: Uint32Array): void {
    const [low, high, half, keys] = [this.#low, this.#high, this.#half, this.#keys];
    const count = keys.length;
    const most = this.#measure(eye, places);
    low.fill(0);
    high.fill(0);
    for (let i = 0; i < count; i++) {
      const key = (keys[i] as number) >>> most.shift;
      // Far ones first
      const turned = most.key - key;
      keys[i] = turned;
      (low[turned & (SLOTS - 1)] as number) += 1;
      (high[turned >>> BITS] as number) += 1;
    }
    for (let slot = 0, l = 0, h = 0; slot < SLOTS; slot++) {
      const [nl, nh] = [low[slot] as number, high[slot] as number];
      low[slot] = l;
      high[slot] = h;
      l += nl;
      h += nh;
    }
    for (let i = 0; i < count; i++) {
      const slot = (keys[i] as number) & (SLOTS - 1);
      half[low[slot] as number] = i;
      (low[slot] as number) += 1;
    }
    for (let k = 0; k < count; k++) {
      const i = half[k] as number;
      const slot = (keys[i] as number) >>> BITS;
      out[high[slot] as number] = i;
      (high[slot] as number) += 1;
    }
  }

  /** Fills in the distances. Gives the largest key, once `shift` makes all fit into two rounds. */
  #measure([ex = 0, ey = 0, ez = 0]: readonly number[], places: Float32Array) {
    const [positions, parts, distances, keys] = [
      ...[this.#positions, this.#parts],
      ...[this.#distances, this.#keys],
    ] as const;
    const m = [...places.subarray(0, 16)] as number[];
    let part = 0;
    let [a = 1, b = 0, c = 0, , d = 0, e = 1, f = 0, , g = 0, h = 0, i = 1, , x = 0, y = 0, z = 0] =
      m;
    let [least, most] = [0xffffffff, 0];
    for (let n = 0, at = 0; n < distances.length; n++, at += 3) {
      const own = parts ? (parts[n] as number) : 0;
      if (own !== part) {
        part = own;
        const o = part * 16;
        [a, b, c] = [places[o], places[o + 1], places[o + 2]] as [number, number, number];
        [d, e, f] = [places[o + 4], places[o + 5], places[o + 6]] as [number, number, number];
        [g, h, i] = [places[o + 8], places[o + 9], places[o + 10]] as [number, number, number];
        [x, y, z] = [places[o + 12], places[o + 13], places[o + 14]] as [number, number, number];
      }
      const px = positions[at] as number;
      const py = positions[at + 1] as number;
      const pz = positions[at + 2] as number;
      const dx = a * px + d * py + g * pz + x - ex;
      const dy = b * px + e * py + h * pz + y - ey;
      const dz = c * px + f * py + i * pz + z - ez;
      distances[n] = dx * dx + dy * dy + dz * dz;
      const key = keys[n] as number;
      if (key < least) least = key;
      if (key > most) most = key;
    }
    let shift = 0;
    while (most >>> shift >= 2 ** 32 || (most >>> shift) - (least >>> shift) >= SLOTS * SLOTS)
      shift += 1;
    return { shift, key: most >>> shift };
  }
}
