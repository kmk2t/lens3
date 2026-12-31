import type { Importer } from "../convert.ts";

/** F3D and F3Z, of Fusion */
const importer: Importer = {
  formats: ["fusion"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./fusion.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
