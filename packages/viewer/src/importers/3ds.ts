import type { Importer } from "../convert.ts";

/** 3DS */
const importer: Importer = {
  formats: ["3ds"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./3ds.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
