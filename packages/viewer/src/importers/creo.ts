import type { Importer } from "../convert.ts";

/** PRT and ASM, of Creo */
const importer: Importer = {
  formats: ["creo"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./creo.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
