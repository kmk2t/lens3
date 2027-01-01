import type { Decoder } from "./decoder.ts";

/**
 * What few models need. Bundlers put a worker and its WASM next to every page that can reach them, so
 * viewer.ts does not import these: `miru3d` fills them in, and `miru3d/glb` does not.
 */
export const parts: {
  decoder?: () => Decoder;
  splats?: () => Promise<typeof import("./splats.ts")>;
} = {};
