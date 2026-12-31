import type { Importer } from "../convert.ts";

/** PRT, of NX */
const importer: Importer = {
  formats: ["nx"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./nx.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
