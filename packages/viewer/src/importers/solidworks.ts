import type { Importer } from "../convert.ts";

/** SLDPRT and SLDASM, of SolidWorks */
const importer: Importer = {
  formats: ["solidworks"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./solidworks.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
