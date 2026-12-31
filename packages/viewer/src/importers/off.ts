import type { Importer } from "../convert.ts";

/** OFF */
const importer: Importer = {
  formats: ["off"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./off.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
