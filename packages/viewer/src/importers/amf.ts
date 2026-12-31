import type { Importer } from "../convert.ts";

/** AMF */
const importer: Importer = {
  formats: ["amf"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./amf.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
