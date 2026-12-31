import type { Importer } from "../convert.ts";

/** Gaussian splats: PLY, SPLAT and SPZ */
const importer: Importer = {
  formats: ["splat", "spz"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./splat.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
