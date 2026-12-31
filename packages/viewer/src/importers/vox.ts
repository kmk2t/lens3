import type { Importer } from "../convert.ts";

/** VOX */
const importer: Importer = {
  formats: ["vox"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./vox.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
