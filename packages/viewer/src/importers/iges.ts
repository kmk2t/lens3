import type { Importer } from "../convert.ts";

const importer: Importer = {
  formats: ["iges"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./iges.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
