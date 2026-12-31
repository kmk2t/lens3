import type { Importer } from "../convert.ts";

const importer: Importer = {
  formats: ["step"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./step.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
