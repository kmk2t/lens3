// Puts the pages together: the head, the bar and the menu of all of them, both languages of the first
// page, the list of the examples with their code, and the docs.
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { stripTypeScriptTypes } from "node:module";
import { join, relative } from "node:path";
import type { Plugin } from "vite";
import { EXAMPLES, type Example, exampleEntries, FROM } from "../examples/list.ts";
import {
  type Entry,
  GITHUB,
  type Lists,
  type PageOptions,
  pageLink,
  SHARE,
  SITE,
  siteBar,
  siteHead,
  type Text,
  writer,
} from "../site/bar.ts";
import { type Plain, words } from "../src/text.ts";
import { codeBlock, docEntries, renderDocs } from "./docs.ts";

const demo = join(import.meta.dirname, "..");
const write = writer();
const lists = (): Lists => ({ examples: exampleEntries, ...docEntries() });
const textOf = (key: string): Text => ({ en: words.en[key as Plain], ja: words.ja[key as Plain] });

const firstPage = (html: string) =>
  html
    .replace(/data-label="(\w+)"/g, (_, key) => write.label(textOf(key)))
    .replace(/<(\w+)([^<>]*?) data-text="(\w+)"([^<>]*)><\/\1>/g, (_, tag, before, key, after) =>
      write.element(tag, textOf(key), `${before}${after}`.trim()),
    );

const card = ({ name, title, about, from }: Example, index: number) =>
  `<li data-from="${from}">
        <a class="card" href="./${name}/">
          <img src="./${name}/preview.webp" alt="" width="960" height="660"${index < 4 ? "" : ' loading="lazy"'} />
          ${write.element("h2", title)}
          ${write.element("p", about)}
          <code>${from}</code>
        </a>
      </li>`;
const filters = () => {
  const all: Text = { en: "All", ja: "すべて" };
  const button = (value: string, name: string, count: number, on: boolean) =>
    `<label><input type="radio" name="from" value="${value}"${on ? " checked" : ""} />${name}<span class="count" translate="no">${count}</span></label>`;
  return [
    button("", write.element("span", all), EXAMPLES.length, true),
    ...FROM.map((from) => {
      const count = EXAMPLES.filter((example) => example.from === from).length;
      return button(from, `<span translate="no">${from}</span>`, count, false);
    }),
  ].join("");
};

const toGuide = ({ path, title: { en, ja } }: Entry): Entry => ({
  path,
  title: { en: `Docs: ${en}`, ja: `Docs: ${ja}` },
});
const above = ({ title, about, name }: Example, options: PageOptions) => {
  const guide = options.lists.guides.find(({ path }) =>
    (typeof path === "string" ? path : path.en).endsWith(
      name === "hello" ? "docs/" : `/${EXAMPLES.find((e) => e.name === name)?.guide}.html`,
    ),
  );
  const source = `${GITHUB}/tree/main/demo/examples/${name}`;
  return `<header>
        ${write.element("h1", title)}
        ${write.element("p", about)}
        <p class="links">${guide ? pageLink(options, toGuide(guide), 'class="button"') : ""}<a class="button" href="${source}" ${write.label({ en: "Source on GitHub", ja: "GitHub のソース" })}>${write.element("span", { en: "Source", ja: "ソース" })}</a></p>
        ${write.element(
          "p",
          {
            en: "Something went wrong in this example. It needs WebGL 2 and a connection.",
            ja: "この例でエラーが起きました。WebGL 2 の使えるブラウザと、通信が必要です。",
          },
          'class="bad" id="failed" role="alert" hidden',
        )}
      </header>`;
};
const below = ({ name }: Example, options: PageOptions) => {
  const code = readFileSync(join(demo, "examples", name, "main.ts"), "utf8").trimEnd();
  const here = EXAMPLES.findIndex((example) => example.name === name);
  const step = (by: number, rel: string) => {
    const entry = options.lists.examples[here + by];
    return entry ? pageLink(options, entry, `rel="${rel}"`) : "";
  };
  return `<section class="source" aria-labelledby="code">
        ${write.element("h2", { en: "The code of this page", ja: "このページのコード" }, 'id="code"')}
        ${codeBlock(code, "ts")}
      </section>
      <nav class="steps" ${write.label({ en: "Previous and next example", ja: "前後の例" })}>${step(-1, "prev")}${step(1, "next")}</nav>`;
};

/** Where the picture of an example is, on the site and in this folder */
const previewOf = ({ name }: Example) => `examples/${name}/preview.webp`;
const sitemap = (pages: readonly string[]) =>
  `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">
${pages.map((page) => `  <url><loc>${SITE}${page.replace(/index\.html$/, "")}</loc></url>\n`).join("")}</urlset>
`;

const named = ({ en, ja }: Text): Text => ({ en: `${en} – miru3d`, ja: `${ja} – miru3d` });
const firstPages = [
  "index.html",
  "examples/index.html",
  ...EXAMPLES.map(({ name }) => `examples/${name}/index.html`),
];

function page(path: string, html: string, script: string): string {
  const example = EXAMPLES.find(({ name }) => path === `examples/${name}/index.html`);
  const of = example
    ? {
        title: named(example.title),
        description: example.about,
        picture: { path: previewOf(example), width: 960, height: 660 },
        main: "example",
      }
    : path === "index.html"
      ? { title: textOf("title"), description: textOf("description"), main: "viewer" }
      : {
          title: named({ en: "Examples", ja: "Examples" }),
          description: {
            en: "One way to use miru3d on each page: something that moves, and the code of it.",
            ja: "1 ページに 1 つの使い方。動くものと、そのコードがあります。",
          },
          main: "examples",
        };
  const options: PageOptions = {
    up: "../".repeat(path.split("/").length - 1) || "./",
    path: path.replace(/index\.html$/, ""),
    lists: lists(),
    ...of,
  };
  const parts: Record<string, () => string> = {
    "site:head": () => siteHead(options, script),
    "site:bar": () => siteBar(options),
    "examples:about": () => write.element("p", options.description),
    "examples:filters": filters,
    "examples:list": () => EXAMPLES.map(card).join("\n      "),
    "example:above": () => (example ? above(example, options) : ""),
    "example:below": () => (example ? below(example, options) : ""),
  };
  return firstPage(html).replace(/<!--(\w+:\w+)-->/g, (all, name) => parts[name]?.() ?? all);
}

export function pages(): Plugin {
  const script = stripTypeScriptTypes(readFileSync(join(demo, "site/site.ts"), "utf8"));
  const scriptFile = `assets/site-${createHash("sha256").update(script).digest("hex").slice(0, 8)}.js`;
  let building = false;
  let docs = new Map<string, string>();
  const scriptOf = (path: string) =>
    building ? "../".repeat(path.split("/").length - 1) + scriptFile : "/site/site.ts";
  return {
    name: "pages",
    config(_, { command, isPreview }) {
      building = command === "build";
      if (!building || isPreview) return;
      docs = new Map(
        [...renderDocs(lists(), scriptOf)].map(([path, html]) => [join(demo, path), html]),
      );
      const input = firstPages.map((path) => join(demo, path));
      return { build: { rolldownOptions: { input: [...input, ...docs.keys()] } } };
    },
    resolveId: (id) => (docs.has(id) ? id : undefined),
    load: (id) => docs.get(id),
    transformIndexHtml: {
      order: "pre",
      handler(html, { filename, path }) {
        if (!html.includes("<!--site:head-->")) return html;
        const file = filename ? relative(demo, filename) : path.slice(1);
        return page(file, html, scriptOf(file));
      },
    },
    generateBundle() {
      this.emitFile({ type: "asset", fileName: scriptFile, source: script });
      // Under the same names as here, since the cards of links name them in full
      for (const fileName of [SHARE.path, ...EXAMPLES.map(previewOf)])
        this.emitFile({ type: "asset", fileName, source: readFileSync(join(demo, fileName)) });
      const all = [...firstPages, ...[...docs.keys()].map((path) => relative(demo, path))];
      this.emitFile({
        type: "asset",
        fileName: "sitemap.xml",
        source: sitemap(all.map((path) => path.replaceAll("\\", "/"))),
      });
    },
    configureServer(server) {
      server.watcher.on("change", (file) => {
        if (/\.md$|\/examples\/[\w-]+\/main\.ts$/.test(file))
          server.ws.send({ type: "full-reload" });
      });
      server.middlewares.use(async (request, response, next) => {
        const path = new URL(request.url ?? "/", "http://localhost").pathname.slice(1);
        if (!/^docs\/([\w/-]+\.html|ja\/)?$/.test(path)) return next();
        const html = renderDocs(lists(), scriptOf).get(path.replace(/\/$/, "/index.html"));
        if (!html) return next();
        response.setHeader("content-type", "text/html; charset=utf-8");
        response.end(await server.transformIndexHtml(`/${path}`, html));
      });
    },
  };
}
