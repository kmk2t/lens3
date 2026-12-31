import type { Importer } from "../convert.ts";

/** IPT and IAM, of Inventor */
const importer: Importer = {
  formats: ["inventor"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./inventor.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
