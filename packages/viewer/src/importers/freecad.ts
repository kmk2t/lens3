import type { Importer } from "../convert.ts";

/** FCStd, of FreeCAD, and BREP */
const importer: Importer = {
  formats: ["freecad"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./freecad.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
