import type { Importer } from "../convert.ts";

/** PAR, PSM and ASM, of Solid Edge */
const importer: Importer = {
  formats: ["solidedge"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./solidedge.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
