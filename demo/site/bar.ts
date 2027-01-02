// The head, the bar and the menu of every page of the site. They are made here and written into the HTML
// when the site is built, so that the pages cannot differ, and so that they are there without JavaScript.

export type Language = "en" | "ja";
export type Text = Readonly<Record<Language, string>>;

export const SITE = "https://kmk2t.github.io/miru3d/";
export const GITHUB = "https://github.com/kmk2t/miru3d";
const NPM = "https://www.npmjs.com/package/miru3d";

export const escapeHtml = (text: string) =>
  text
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");

export function writer(language?: Language) {
  const attribute = (name: string, of: string, { en, ja }: Text) =>
    language
      ? `${name}="${escapeHtml(language === "ja" ? ja : en)}"`
      : `${name}="${escapeHtml(en)}" data-ja-${of}="${escapeHtml(ja)}"`;
  return {
    element: (tag: string, { en, ja }: Text, attributes = "") => {
      const name = tag + (attributes && ` ${attributes}`);
      if (language) return `<${name}>${escapeHtml(language === "ja" ? ja : en)}</${tag}>`;
      const other = en === ja ? 'translate="no"' : `data-ja="${escapeHtml(ja)}"`;
      return `<${name} ${other}>${escapeHtml(en)}</${tag}>`;
    },
    label: (text: Text) => attribute("aria-label", "label", text),
    content: (text: Text) => attribute("content", "content", text),
    href: (text: Text) => attribute("href", "href", text),
  };
}

const svg = (paths: string) =>
  `<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">${paths}</svg>`;
const MARK =
  '<svg viewBox="0 0 32 32" aria-hidden="true"><ellipse cx="16" cy="16" rx="15" ry="6" transform="rotate(-24 16 16)"/><circle cx="16" cy="16" r="7"/></svg>';
const GITHUB_MARK =
  '<svg viewBox="0 0 16 16" aria-hidden="true" fill="currentColor"><path d="M8 0C3.58 0 0 3.58 0 8c0 3.54 2.29 6.53 5.47 7.59.4.07.55-.17.55-.38 0-.19-.01-.82-.01-1.49-2.01.37-2.53-.49-2.69-.94-.09-.23-.48-.94-.82-1.13-.28-.15-.68-.52-.01-.53.63-.01 1.08.58 1.23.82.72 1.21 1.87.87 2.33.66.07-.52.28-.87.51-1.07-1.78-.2-3.64-.89-3.64-3.95 0-.87.31-1.59.82-2.15-.08-.2-.36-1.02.08-2.12 0 0 .67-.21 2.2.82.64-.18 1.32-.27 2-.27s1.36.09 2 .27c1.53-1.04 2.2-.82 2.2-.82.44 1.1.16 1.92.08 2.12.51.56.82 1.27.82 2.15 0 3.07-1.87 3.75-3.65 3.95.29.25.54.73.54 1.48 0 1.07-.01 1.93-.01 2.2 0 .21.15.46.55.38A8.013 8.013 0 0 0 16 8c0-4.42-3.58-8-8-8z"/></svg>';
const THEME = svg(
  '<circle cx="12" cy="12" r="8"/><path d="M12 4a8 8 0 0 1 0 16z" fill="currentColor"/>',
);
const MENU = svg('<path d="M4 7h16M4 12h16M4 17h16"/>');
const CLOSE = svg('<path d="M6 6l12 12M18 6L6 18"/>');

export interface Entry {
  path: Text | string;
  title: Text;
  code?: boolean;
}
export interface Lists {
  examples: readonly Entry[];
  guides: readonly Entry[];
  reference: readonly Entry[];
}

/** A picture of the site, for the card of a link that someone shares */
export interface Picture {
  path: string;
  width: number;
  height: number;
}
export const SHARE: Picture = { path: "share.png", width: 1200, height: 630 };

export interface PageOptions {
  up: string;
  path: string;
  title: Text;
  description: Text;
  /** Left out, it is that of the site. */
  picture?: Picture;
  lists: Lists;
  language?: Language;
  other?: string;
  main: string;
}

const both = (text: Text | string): Text =>
  typeof text === "string" ? { en: text, ja: text } : text;

export function pageLink(
  { up, path: here, language }: Pick<PageOptions, "up" | "path" | "language">,
  { path, title, code }: Entry,
  attributes = "",
): string {
  const write = writer(language);
  const to = both(path);
  const ways = { en: up + to.en, ja: up + to.ja };
  const href = ways.en === ways.ja ? `href="${ways.en}"` : write.href(ways);
  const current = here === to.en || here === to.ja ? ' aria-current="page"' : "";
  const text = code ? `<code>${escapeHtml(title.en)}</code>` : undefined;
  const all = `${href}${current}${attributes && ` ${attributes}`}`;
  return text ? `<a ${all}>${text}</a>` : write.element("a", title, all);
}

export function siteHead(
  { up, path, title, description, picture = SHARE, language }: PageOptions,
  script: string,
): string {
  const write = writer(language);
  // Who makes a card of a link runs no script, so the language of the page as it is sent counts.
  const property = (name: string, content: Text | string | number) =>
    `<meta property="og:${name}" content="${escapeHtml(
      typeof content === "object" ? content[language ?? "en"] : String(content),
    )}" />`;
  return [
    '<meta charset="utf-8" />',
    '<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover" />',
    '<meta name="color-scheme" content="light dark" />',
    write.element("title", title),
    `<meta name="description" ${write.content(description)} />`,
    `<link rel="canonical" href="${SITE}${path}" />`,
    property("type", "website"),
    property("site_name", "miru3d"),
    property("url", SITE + path),
    property("title", title),
    property("description", description),
    property("image", SITE + picture.path),
    property("image:width", picture.width),
    property("image:height", picture.height),
    '<meta name="twitter:card" content="summary_large_image" />',
    '<link rel="expect" href="#site-bar" blocking="render" />',
    `<link rel="icon" href="${up}src/icon.svg" type="image/svg+xml" />`,
    `<script vite-ignore src="${script}"></script>`,
    `<link rel="stylesheet" href="${up}site/site.css" />`,
  ].join("\n    ");
}

export const DOCS: Entry = {
  path: { en: "docs/", ja: "docs/ja/" },
  title: { en: "Docs", ja: "Docs" },
};
export const EXAMPLES: Entry = { path: "examples/", title: { en: "Examples", ja: "Examples" } };

export function siteBar(options: PageOptions): string {
  const { up, path, language, other, lists, main } = options;
  const write = writer(language);
  // The part of the site counts as the current page on all its pages.
  const part = (entry: Entry, class_ = "") =>
    pageLink(
      { ...options, path: path.startsWith(both(entry.path).en) ? both(entry.path).en : path },
      entry,
      class_,
    );
  const hidden = (name: string, text: Text) =>
    `<span class="${name}">${write.element("span", text, 'class="hidden"')}</span>`;
  const list = (entries: readonly Entry[]) =>
    `<ul>${entries.map((entry) => `<li>${pageLink(options, entry)}</li>`).join("")}</ul>`;
  const out = (href: string, text: Text) =>
    `<li>${write.element("a", text, `href="${href}"`)}</li>`;
  const languageButton = other
    ? `<a id="site-language" href="${other}" hreflang="${language === "ja" ? "en" : "ja"}" lang="${language === "ja" ? "en" : "ja"}">${language === "ja" ? "English" : "日本語"}</a>`
    : '<button type="button" id="site-language" lang="ja" data-ja-lang="en" data-ja="English">日本語</button>';
  const icon = (id: string, more = "") =>
    `<button type="button" class="icon" ${id ? `id="${id}"` : ""}${more}>`;

  return `${write.element("a", { en: "Skip to the content", ja: "本文へ進む" }, `class="skip" href="#${main}"`)}
    <header class="site-bar" id="site-bar">
      <a class="site-name" href="${up}" translate="no">${MARK}miru3d</a>
      <nav ${write.label({ en: "Site", ja: "サイト" })}>
        ${part(DOCS, 'class="wide"')}
        ${part(EXAMPLES, 'class="wide"')}
        <a class="icon" href="${GITHUB}" aria-label="GitHub">${GITHUB_MARK}</a>
      </nav>
      <span class="rule"></span>
      ${languageButton}
      ${icon("site-theme")}${THEME}${hidden("to-dark", { en: "Use the dark theme", ja: "暗い表示にする" })}${hidden("to-light", { en: "Use the light theme", ja: "明るい表示にする" })}</button>
      ${icon("site-menu-button", ` popovertarget="site-menu" ${write.label({ en: "Menu", ja: "メニュー" })}`)}${MENU}</button>
      <nav class="site-menu" id="site-menu" popover ${write.label({ en: "All pages", ja: "すべてのページ" })}>
        ${icon("", ` popovertarget="site-menu" popovertargetaction="hide" ${write.label({ en: "Close the menu", ja: "メニューを閉じる" })}`)}${CLOSE}</button>
        ${list([{ path: "", title: { en: "Viewer", ja: "ビューア" } }])}
        ${write.element("h2", { en: "Guides", ja: "ガイド" })}
        ${list(lists.guides)}
        ${write.element("h2", { en: "Examples", ja: "例" })}
        ${list([{ ...EXAMPLES, title: { en: "All examples", ja: "すべての例" } }, ...lists.examples])}
        ${write.element("h2", { en: "Reference", ja: "API の一覧" })}
        ${list(lists.reference)}
        ${write.element("h2", { en: "More", ja: "そのほか" })}
        <ul>${out(NPM, { en: "miru3d on npm", ja: "npm の miru3d" })}${out(GITHUB, { en: "Source on GitHub", ja: "GitHub のソース" })}${out(`${up}NOTICE.txt`, { en: "Licenses of the code of this site", ja: "このサイトのコードのライセンス" })}</ul>
      </nav>
    </header>`;
}
