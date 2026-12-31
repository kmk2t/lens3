import type { Importer } from "../convert.ts";

/** PMX and PMD */
const importer: Importer = {
  formats: ["pmx", "pmd"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./mmd.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
