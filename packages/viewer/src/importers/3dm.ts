import type { Importer } from "../convert.ts";

/** 3DM, of Rhino */
const importer: Importer = {
  formats: ["3dm"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./3dm.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
