import type { Importer } from "../convert.ts";

/** BVH */
const importer: Importer = {
  formats: ["bvh"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./bvh.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
