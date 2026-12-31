import type { Importer } from "../convert.ts";

/** X3D and VRML */
const importer: Importer = {
  formats: ["vrml", "x3d"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./x3d.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
