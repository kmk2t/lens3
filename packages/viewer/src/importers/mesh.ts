import type { Importer } from "../convert.ts";

/** OBJ, STL and PLY */
const importer: Importer = {
  formats: ["obj", "stl", "ply"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./mesh.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
