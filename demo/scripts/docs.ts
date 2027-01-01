// Makes the pages of the docs from Markdown: the guides in ../docs, which GitHub shows too, and the
// reference, which reference.ts writes from the types of the package.
import { existsSync, readFileSync, statSync } from "node:fs";
import { join, posix } from "node:path";
import hljs from "highlight.js/lib/core";
import bash from "highlight.js/lib/languages/bash";
import javascript from "highlight.js/lib/languages/javascript";
import typescript from "highlight.js/lib/languages/typescript";
import xml from "highlight.js/lib/languages/xml";
import { Marked, Renderer, type Token, type Tokens } from "marked";
import {
  type Entry,
  escapeHtml,
  GITHUB,
  type Language,
  type Lists,
  type PageOptions,
  pageLink,
  SITE,
  siteBar,
  siteHead,
  writer,
} from "../site/bar.ts";
import { headingIds } from "./check-site.mjs";
import { REFERENCE, referenceOf } from "./reference.ts";

const repo = join(import.meta.dirname, "../..");

/** The guides, in the order to read them. Each is in ../docs and in ../docs/ja. */
export const GUIDES = [
  "getting-started",
  "open-files",
  "formats",
  "light-and-shadows",
  "camera-and-controls",
  "animation",
  "edit",
  "errors",
  "csp-and-electron",
];

interface Doc {
  /** The path of the page from the top of the site */
  path: string;
  markdown: string;
  /** Of a guide: its language, the same guide in the other one, and its file in the repository */
  language?: Language;
  other?: string;
  source?: string;
}

const LANGUAGES = ["en", "ja"] as const;
const folderOf = (language: Language) => (language === "ja" ? "ja/" : "");
/** The first guide is what `docs/` shows. */
const pathOf = (guide: string, language: Language) =>
  `docs/${folderOf(language)}${guide === GUIDES[0] ? "" : `${guide}.html`}`;

function guide(name: string, language: Language) {
  const source = `demo/docs/${folderOf(language)}${name}.md`;
  return {
    path: pathOf(name, language),
    markdown: readFileSync(join(repo, source), "utf8"),
    language,
    other: pathOf(name, language === "ja" ? "en" : "ja"),
    source,
  };
}
const allDocs = (): Doc[] => [
  ...LANGUAGES.flatMap((language) => GUIDES.map((name) => guide(name, language))),
  ...REFERENCE.map(({ name }) => ({
    path: `docs/reference/${name}.html`,
    markdown: referenceOf(name),
  })),
];

function textOf(tokens: Token[]): string {
  return tokens
    .map((token) => {
      if (token.type === "html") return "";
      if ("tokens" in token && token.tokens) return textOf(token.tokens);
      return "text" in token ? String(token.text) : "";
    })
    .join("");
}
/** The text of the first heading, or of the first paragraph */
function firstOf(markdown: string, type: "heading" | "paragraph") {
  const found = new Marked().lexer(markdown).find((token) => token.type === type);
  return textOf((found as Tokens.Generic | undefined)?.tokens ?? []);
}

// The languages of the code in the docs, by the name after the fence
const CODE = { ts: typescript, js: javascript, html: xml, sh: bash };
for (const [name, language] of Object.entries(CODE)) hljs.registerLanguage(name, language);

/** A block of code with a button to copy it. Keys scroll it, which Safari needs the tabindex for. */
export function codeBlock(code: string, lang = "", language?: Language): string {
  const write = writer(language);
  const html = Object.hasOwn(CODE, lang)
    ? hljs.highlight(code, { language: lang }).value
    : escapeHtml(code);
  const long = code.trim().includes("\n") ? " long" : "";
  return `<div class="code${long}"><pre tabindex="0" role="region" ${write.label({ en: "Code", ja: "コード" })}><code translate="no">${html}</code></pre>${write.element("button", { en: "Copy", ja: "コピー" }, 'type="button" data-copy')}</div>\n`;
}

/** Where a link of the Markdown leads on the site: to the page of a file, or to the file on GitHub */
export function linkOf(href: string, { path: page, source = "" }: Pick<Doc, "path" | "source">) {
  if (href.startsWith("#")) return href;
  const up = "../".repeat(page.split("/").length - 1);
  if (href.startsWith(SITE)) return up + href.slice(SITE.length);
  if (/^[a-z][\w+.-]*:/i.test(href)) return href;
  const [path = "", hash] = href.split("#");
  const anchor = hash === undefined ? "" : `#${hash}`;
  const target = posix.join(posix.dirname(source), path);
  const [, ja, name = ""] = /^demo\/docs\/(ja\/)?([\w-]+)\.md$/.exec(target) ?? [];
  if (GUIDES.includes(name)) return up + pathOf(name, ja ? "ja" : "en") + anchor;
  if (target.startsWith("demo/examples/")) return up + target.slice("demo/".length) + anchor;
  const file = join(repo, target);
  const kind = existsSync(file) && statSync(file).isDirectory() ? "tree" : "blob";
  return `${GITHUB}/${kind}/main/${target.replace(/\/$/, "")}${anchor}`;
}

interface Heading {
  depth: number;
  id: string;
  html: string;
}
function toHtml(doc: Doc): { html: string; headings: Heading[] } {
  const idOf = headingIds();
  const headings: Heading[] = [];
  const write = writer(doc.language);
  const marked = new Marked({
    walkTokens(token) {
      if (token.type === "link" || token.type === "image") token.href = linkOf(token.href, doc);
    },
    renderer: {
      heading({ tokens, depth }: Tokens.Heading) {
        const html = this.parser.parseInline(tokens).replace(/<\/?a\b[^>]*>/g, "");
        const id = escapeHtml(idOf(textOf(tokens)));
        headings.push({ depth, id, html });
        const text = depth === 1 ? html : `<a href="#${id}">${html}</a>`;
        // With the tabindex, a link to the heading moves the focus there too.
        return `<h${depth} id="${id}" tabindex="-1">${text}</h${depth}>\n`;
      },
      table(token: Tokens.Table) {
        const label = write.label({ en: "Table", ja: "表" });
        return `<div class="scroll" tabindex="0" role="region" ${label}>${Renderer.prototype.table.call(this, token)}</div>\n`;
      },
      // The pictures are those of the examples, which have one size.
      image: ({ href, text }: Tokens.Image) =>
        `<img src="${escapeHtml(href)}" alt="${escapeHtml(text)}" width="960" height="660" />`,
      code: ({ text, lang }: Tokens.Code) => codeBlock(text, lang, doc.language),
    },
  });
  return { html: marked.parse(doc.markdown, { async: false }), headings };
}

/** The pages of the docs, for the menu */
export const docEntries = (): Pick<Lists, "guides" | "reference"> => ({
  guides: GUIDES.map((name): Entry => {
    const [en, ja] = [guide(name, "en"), guide(name, "ja")];
    return {
      path: { en: en.path, ja: ja.path },
      title: { en: firstOf(en.markdown, "heading"), ja: firstOf(ja.markdown, "heading") },
    };
  }),
  reference: REFERENCE.map(({ name, title }) => ({
    path: `docs/reference/${name}.html`,
    title: { en: title, ja: title },
    code: true,
  })),
});

function layout(doc: Doc, lists: Lists, scriptOf: (path: string) => string): string {
  const { path, language, other, source } = doc;
  const { html, headings } = toHtml(doc);
  const up = "../".repeat(path.split("/").length - 1);
  const same = (text: string) => ({ en: text, ja: text });
  const options: PageOptions = {
    ...{ up, path, lists, language, main: "doc" },
    other: other && up + other,
    title: same(`${firstOf(doc.markdown, "heading")} – miru3d`),
    description: same(firstOf(doc.markdown, "paragraph")),
  };
  const write = writer(language);
  const list = (links: readonly Entry[]) =>
    `<ul>${links.map((entry) => `<li>${pageLink(options, entry)}</li>`).join("")}</ul>`;
  const entries = [...lists.guides, ...lists.reference];
  const here = entries.findIndex(({ path: to }) =>
    typeof to === "string" ? to === path : to.en === path || to.ja === path,
  );
  const step = (by: number, rel: string) => {
    const entry = entries[here + by];
    return entry ? pageLink(options, entry, `rel="${rel}"`) : "";
  };
  const parts = headings
    .filter(({ depth }) => depth === 2 || depth === 3)
    .map(({ depth, id, html }) => `<li class="depth-${depth}"><a href="#${id}">${html}</a></li>`);
  const onGitHub = { en: "This page on GitHub", ja: "GitHub でこのページを見る" };
  return `<!doctype html>
<html lang="${language ?? "en"}"${language ? " data-fixed" : ""}>
  <head>
    ${siteHead(options, scriptOf(path))}
    <link rel="stylesheet" href="${up}site/docs.css" />
    <script type="module" src="${up}site/page.ts"></script>
  </head>
  <body>
    ${siteBar(options)}
    <div class="docs">
      <nav class="toc" ${write.label({ en: "All docs", ja: "Docs の一覧" })}>
        ${write.element("h2", { en: "Guides", ja: "ガイド" })}
        ${list(lists.guides)}
        ${write.element("h2", { en: "Reference", ja: "API の一覧（英語）" })}
        ${list(lists.reference)}
      </nav>
      <main id="doc" tabindex="-1">
        ${language ? "" : '<p class="english" lang="ja">API の一覧は英語だけです。</p>'}
        <article${language ? "" : ' lang="en"'}>${html}</article>
        <footer>
          <nav class="steps" ${write.label({ en: "Previous and next page", ja: "前後のページ" })}>${step(-1, "prev")}${step(1, "next")}</nav>
          ${source ? write.element("a", onGitHub, `href="${GITHUB}/blob/main/${source}"`) : ""}
        </footer>
      </main>
      <nav class="toc here" aria-labelledby="here">
        ${write.element("h2", { en: "On this page", ja: "このページ" }, 'id="here"')}
        <ul${language ? "" : ' lang="en"'}>${parts.join("")}</ul>
      </nav>
    </div>
  </body>
</html>
`;
}

/** The HTML of every page of the docs, by its file on the site */
export const renderDocs = (lists: Lists, scriptOf: (path: string) => string) =>
  new Map(
    allDocs().map((doc) => [
      doc.path.endsWith("/") ? `${doc.path}index.html` : doc.path,
      layout(doc, lists, scriptOf),
    ]),
  );
