import type { Importer } from "../convert.ts";

/** COLLADA */
const importer: Importer = {
  formats: ["dae"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./dae.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
