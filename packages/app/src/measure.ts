/** A number with about three digits that matter */
function short(value: number): string {
  const digits = value >= 100 ? 0 : value >= 10 ? 1 : 2;
  return value.toFixed(digits);
}

/** A number of a file, without the noise of 32 bits. `largest` is the one it is shown with. */
export const plain = (value: number, largest = value): string =>
  String(Number(value.toPrecision(largest >= 1000 ? 6 : 4)));

/** Width, height and depth. Given in meters, or in a unit that nobody knows. */
export function dimensions(size: readonly number[], hasUnit: boolean): string {
  const largest = Math.max(...size);
  if (!hasUnit) return size.map((v) => plain(v, largest)).join(" × ");
  const [unit, factor] = largest >= 1 ? ["m", 1] : largest >= 0.01 ? ["cm", 100] : ["mm", 1000];
  return `${size.map((v) => short(v * (factor as number))).join(" × ")} ${unit}`;
}

export function fileSize(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`;
  if (bytes < 999_500) return `${Math.round(bytes / 1000)} KB`;
  return `${(bytes / 1e6).toFixed(1)} MB`;
}

/** A floor for a model: the lines are 1, 2 or 5 times a power of ten apart. */
export function floor(min: readonly number[], max: readonly number[]) {
  const [x = 0, y = 0, z = 0] = min;
  const [X = 0, Y = 0, Z = 0] = max;
  // A little less, so that rounding does not make a step of 5 one of 10
  const reach = Math.max(X - x, Z - z, (Y - y) / 2, 1e-4) * 0.999;
  const power = 10 ** Math.floor(Math.log10(reach / 4));
  const step = ([1, 2, 5, 10].find((n) => n * power >= reach / 4) ?? 10) * power;
  // On whole steps, so that a model near the origin sees the lines cross there.
  const middle = (a: number, b: number) => Math.round((a + b) / 2 / step) * step;
  return {
    ...{ size: step * 20, divisions: 20 },
    at: [middle(x, X), y, middle(z, Z)] as const,
  };
}
