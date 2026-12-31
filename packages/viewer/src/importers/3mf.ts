import type { Importer } from "../convert.ts";

/** 3MF */
const importer: Importer = {
  formats: ["3mf"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./3mf.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
