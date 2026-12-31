import type { Importer } from "../convert.ts";

/** Alembic */
const importer: Importer = {
  formats: ["abc"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./abc.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
