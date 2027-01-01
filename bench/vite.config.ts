import { join } from "node:path";
import { defineConfig } from "vite";

const root = join(import.meta.dirname, "..");
const source = join(root, "packages/viewer/src");

export default defineConfig({
  root: join(import.meta.dirname, "pages"),
  publicDir: false,
  cacheDir: join(root, "node_modules/.vite-bench"),
  resolve: {
    alias: [
      { find: /^miru3d$/, replacement: join(source, "index.ts") },
      { find: /^miru3d\/importers\/(.*)$/, replacement: join(source, "importers/$1.ts") },
    ],
  },
  worker: { format: "es" },
  build: {
    ...{ outDir: join(root, "dist/bench"), emptyOutDir: true, target: "es2024" },
    chunkSizeWarningLimit: 2000,
    rolldownOptions: {
      input: ["miru3d.html", "three.html"].map((name) => join(import.meta.dirname, "pages", name)),
    },
  },
});
