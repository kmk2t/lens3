import { readFileSync } from "node:fs";
import { join } from "node:path";
import { defineConfig, type Plugin } from "vite";

// The page talks to nobody, and runs no code that comes as text. The Mac app sends the same rules
// as a header (apps/desktop/src/web.rs).
const policy = [
  "default-src 'self'",
  "script-src 'self' 'wasm-unsafe-eval'",
  "img-src 'self' blob: data:",
  "object-src 'none'",
  "base-uri 'none'",
  "form-action 'none'",
].join("; ");

const contentPolicy: Plugin = {
  name: "content-policy",
  apply: "build",
  transformIndexHtml: () => [
    {
      tag: "meta",
      attrs: { "http-equiv": "Content-Security-Policy", content: policy },
      injectTo: "head-prepend",
    },
  ],
};

// The licenses go where the code goes.
const notices: Plugin = {
  name: "notices",
  apply: "build",
  generateBundle() {
    const source = readFileSync(join(import.meta.dirname, "../../THIRD_PARTY_NOTICES"), "utf8");
    this.emitFile({ type: "asset", fileName: "THIRD_PARTY_NOTICES.txt", source });
  },
};

export default defineConfig({
  root: import.meta.dirname,
  // Works from any folder of a server.
  base: "./",
  // The viewer from its source, as tsconfig.json has it, and not the package that is made of it
  resolve: { tsconfigPaths: true },
  plugins: [contentPolicy, notices],
  worker: { format: "es" },
  build: {
    target: ["es2024", "safari17.4"],
    emptyOutDir: true,
    modulePreload: { polyfill: false },
  },
});
