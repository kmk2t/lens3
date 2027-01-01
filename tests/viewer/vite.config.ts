import { readFileSync } from "node:fs";
import { join } from "node:path";
import { defineConfig, type Plugin } from "vite";

const root = join(import.meta.dirname, "../..");

/** The code for editing, exactly as it is in the guide */
const guide: Plugin = {
  name: "guide",
  resolveId: (id) => (id === "virtual:guide" ? id : undefined),
  load(id) {
    if (id !== "virtual:guide") return undefined;
    const text = readFileSync(join(root, "demo/docs/edit.md"), "utf8");
    const all = [...text.matchAll(/^```js\n(.*?)^```$/gms)].map((m) => m[1] ?? "");
    const code = all.find((c) => c.includes('"miru3d/edit"'));
    return code ?? this.error("the guide has no example for editing");
  },
};

/**
 * `/moved/<path>` is a server that has the models and images at another address: `/new/<path>`.
 * `/new` tells which of them were asked for there.
 */
const moved: Plugin = {
  name: "moved",
  configurePreviewServer({ middlewares }) {
    const asked = new Set<string>();
    middlewares.use((req, res, next) => {
      if (req.url === "/new") return void res.end(JSON.stringify([...asked]));
      const [, at, path] = /^\/(moved|new)(\/.*)$/.exec(req.url ?? "") ?? [];
      if (path && at === "moved" && /\.(gltf|png)$/.test(path)) {
        return void res.writeHead(302, { location: `/new${path}` }).end();
      }
      if (path) req.url = path;
      if (path && at === "new") asked.add(path);
      next();
    });
  },
};

export default defineConfig({
  root: import.meta.dirname,
  publicDir: join(root, "fixtures"),
  cacheDir: join(root, "node_modules/.vite-tests"),
  plugins: [guide, moved],
  resolve: {
    alias: [
      { find: /^miru3d$/, replacement: join(root, "packages/viewer/src/index.ts") },
      {
        find: /^miru3d\/edit$/,
        replacement: join(root, "packages/viewer/src/edit/index.ts"),
      },
      {
        find: /^miru3d\/importers\/(.*)$/,
        replacement: join(root, "packages/viewer/src/importers/$1.ts"),
      },
    ],
  },
  worker: { format: "es" },
  build: {
    ...{ outDir: join(root, "dist/tests"), emptyOutDir: true, target: "es2024" },
    rolldownOptions: {
      input: ["index.html", "example.html"].map((name) => join(import.meta.dirname, name)),
    },
  },
});
