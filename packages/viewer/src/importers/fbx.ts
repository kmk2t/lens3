import type { Importer } from "../convert.ts";

/** FBX */
const importer: Importer = {
  formats: ["fbx"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./fbx.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
