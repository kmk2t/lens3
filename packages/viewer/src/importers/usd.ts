import type { Importer } from "../convert.ts";

/** USD: USDA, USDC and USDZ */
const importer: Importer = {
  formats: ["usd"],
  // Bundlers find the file only when it is written like this, in one expression.
  start: () => new Worker(new URL("./usd.worker.ts", import.meta.url), { type: "module" }),
};
export default importer;
