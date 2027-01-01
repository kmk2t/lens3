import { readFileSync } from "node:fs";
import { join } from "node:path";
import { defineConfig, type Plugin } from "vite";
import { type Plain, words } from "./src/text.ts";

// The page talks to nobody but its own server, and runs no code that comes as text.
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

/** Writes the English text into the page, for what reads it without running it. */
const english: Plugin = {
  name: "english",
  transformIndexHtml: {
    order: "pre",
    handler: (html) =>
      html
        .replace(/data-text="(\w+)"([^>]*)>/g, (all, key) => all + words.en[key as Plain])
        .replace(/data-content="(\w+)" content=""/g, (all, key) =>
          all.replace('""', `"${words.en[key as Plain]}"`),
        ),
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
  plugins: [english, contentPolicy, notices],
  assetsInclude: ["**/*.vox", "**/*.spz"],
  build: {
    target: ["es2024", "safari17.5"],
    // The policy refuses models that are written into the code.
    assetsInlineLimit: 0,
  },
});
