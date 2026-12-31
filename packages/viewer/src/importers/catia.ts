import type { Importer } from "../convert.ts";

/** CATPart and CATProduct, of CATIA V5 */
const importer: Importer = {
  formats: ["catia"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./catia.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
