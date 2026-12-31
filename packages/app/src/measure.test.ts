import { expect, test } from "vitest";
import { dimensions, fileSize, floor } from "./measure.ts";

test("picks the unit by the largest side", () => {
  expect(dimensions([1.2, 3, 8.1], true)).toBe("1.20 × 3.00 × 8.10 m");
  expect(dimensions([12.34, 120, 0.5], true)).toBe("12.3 × 120 × 0.50 m");
  expect(dimensions([0.2, 0.031, 0], true)).toBe("20.0 × 3.10 × 0.00 cm");
  expect(dimensions([0.002, 0.0005, 0.001], true)).toBe("2.00 × 0.50 × 1.00 mm");
  expect(dimensions([12, 3.25, 2000], false)).toBe("12 × 3.25 × 2000");
});

test("writes the size of files", () => {
  expect([999, 1000, 41_300, 999_499, 5_200_000].map(fileSize)).toEqual([
    "999 B",
    "1 KB",
    "41 KB",
    "999 KB",
    "5.2 MB",
  ]);
});

test("the floor is under the model, wider than it, with round steps", () => {
  const { size, divisions, at } = floor([-0.6, 0.1, -4], [0.6, 3, 4.1]);
  expect(size / divisions).toBeCloseTo(5);
  expect(at).toEqual([0, 0.1, 0]);
  const small = floor([1, 0, 1], [1.02, 0.01, 1.02]);
  expect(small.size / small.divisions).toBeCloseTo(0.005);
  expect(small.at[0]).toBeCloseTo(1.01);
});
