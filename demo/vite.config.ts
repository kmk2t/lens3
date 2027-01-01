import { readFileSync } from "node:fs";
import { join } from "node:path";
import { defineConfig, type Plugin } from "vite";
import { pages } from "./scripts/pages.ts";

// The pages talk to nobody but their own server, and run no code that comes as text.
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

// Vite puts the styles at the end of the head. Before the scripts, the browser knows from the start
// that the page takes part in the transition from the page before it.
const stylesFirst: Plugin = {
  name: "styles-first",
  apply: "build",
  transformIndexHtml: {
    order: "post",
    handler(html) {
      const styles = html.match(/<link rel="stylesheet"[^>]*>\s*/g) ?? [];
      const rest = styles.reduce((text, style) => text.replace(style, ""), html);
      return rest.replace('<link rel="expect"', () => `${styles.join("")}<link rel="expect"`);
    },
  },
};

// The licenses of miru3d, and of the code in it, go where its code goes.
const notices: Plugin = {
  name: "notices",
  apply: "build",
  generateBundle() {
    const from = join(import.meta.dirname, "node_modules/miru3d");
    const source = ["LICENSE", "NOTICE"]
      .map((name) => readFileSync(join(from, name), "utf8"))
      .join("\n\n");
    this.emitFile({ type: "asset", fileName: "NOTICE.txt", source });
  },
};

export default defineConfig({
  root: import.meta.dirname,
  // Works from any folder of a server, such as /miru3d/ on GitHub Pages.
  base: "./",
  appType: "mpa",
  plugins: [pages(), contentPolicy, stylesFirst, notices],
  assetsInclude: ["**/*.vox", "**/*.spz"],
  build: {
    target: ["es2024", "safari17.5"],
    // The policy refuses models that are written into the code.
    assetsInlineLimit: 0,
  },
});
