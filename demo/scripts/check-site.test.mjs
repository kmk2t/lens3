import { describe, expect, test } from "vitest";
import {
  badCard,
  brokenLinks,
  exportedNames,
  headingIds,
  unpaired,
  untranslated,
} from "./check-site.mjs";

const reader = (files) => (path) => files[path];

describe("the links of the site", () => {
  const site = {
    "index.html": '<a href="docs/">Docs</a><img src="./a%20b.webp">',
    "a b.webp": "",
    "docs/index.html": '<h2 id="光">光</h2><a href="#光">a</a><a href="../#top">b</a>',
  };
  const broken = (html, repo) =>
    brokenLinks(
      ["docs/page.html"],
      reader({ ...site, "docs/page.html": html }),
      reader(repo ?? {}),
    );

  test("are fine when what they lead to is there", () => {
    expect(brokenLinks(["index.html"], reader(site))).toEqual([]);
    expect(broken('<a href="./#%E5%85%89">a</a><a href="../">b</a>')).toEqual([]);
    expect(broken('<a href="https://example.com/#x">a</a><a href="mailto:a@b.c">b</a>')).toEqual(
      [],
    );
  });

  test("are found when a page, a file or a heading is not there", () => {
    expect(broken('<a href="gone.html">a</a>')).toEqual([
      "docs/page.html: gone.html is not on the site",
    ]);
    expect(broken('<img src="../gone.webp">')).toHaveLength(1);
    expect(broken('<a href="./#gone">a</a>')).toEqual([
      "docs/page.html: ./#gone has no element with that id",
    ]);
    expect(broken('<a href="#gone">a</a>')).toHaveLength(1);
    expect(broken('<a href="./" data-ja-href="ja/">a</a>')).toHaveLength(1);
  });

  test("are found when a file or a heading is not in the repository", () => {
    const link = (path) => `<a href="https://github.com/kmk2t/miru3d/blob/main/${path}">a</a>`;
    const repo = { "README.md": "# miru3d\n\n## What it opens\n\n```sh\n# no heading\n```\n" };
    expect(broken(link("README.md#what-it-opens"), repo)).toEqual([]);
    expect(broken(link("README.md#no-heading"), repo)).toHaveLength(1);
    expect(broken(link("GONE.md"), repo)).toHaveLength(1);
  });
});

test("the card of a link needs its words and a picture that is on the site", () => {
  const card = (image) =>
    Object.entries({ title: "x", description: "x", url: "x", image })
      .map(([name, content]) => `<meta property="og:${name}" content="${content}" />`)
      .join("\n");
  const read = reader({ "share.png": "" });
  expect(badCard(card("https://a.b/share.png"), "https://a.b/", read)).toEqual([]);
  expect(badCard(card("https://a.b/gone.png"), "https://a.b/", read)).toHaveLength(1);
  expect(badCard(card("./share.png"), "https://a.b/", read)).toHaveLength(1);
  expect(badCard("", "https://a.b/", read)).toHaveLength(4);
});

test("headings have the ids that GitHub gives them", () => {
  const idOf = headingIds();
  expect(
    ["What it opens", "CSP and Electron!", "直せないとき・保存できないとき", "A", "A", "A 1"].map(
      idOf,
    ),
  ).toEqual([
    "what-it-opens",
    "csp-and-electron",
    "直せないとき保存できないとき",
    "a",
    "a-1",
    "a-1-1",
  ]);
});

test("the guides of both languages have the same parts", () => {
  const en = "# A\n\n```js\n# no heading\n```\n\n## B\n";
  expect(unpaired(en, "# あ\n\n```js\n```\n\n## い\n")).toEqual([]);
  expect(unpaired(en, "# あ\n\n```js\n```\n")).toHaveLength(1);
  expect(unpaired(en, "# あ\n\n## い\n")).toHaveLength(1);
  expect(unpaired(en, undefined)).toHaveLength(1);
});

test("English without Japanese next to it is found", () => {
  expect(untranslated('<p data-ja="あ">One</p><code>load</code><p translate="no">GLB</p>')).toEqual(
    [],
  );
  expect(untranslated('<ul lang="en"><li><a>Functions</a></li></ul>')).toEqual([]);
  expect(untranslated("<p>One</p>")).toEqual(["One"]);
  expect(untranslated("<button><svg><path /></svg>Open</button>")).toEqual(["Open"]);
  expect(untranslated("<p><!-- a note --></p><script>const one = 1;</script>")).toEqual([]);
  expect(untranslated("<!-- <script> --><p>Two</p><script></script>")).toEqual(["Two"]);
  expect(untranslated('<button aria-label="Close"></button>')).toEqual(["Close"]);
  expect(untranslated('<button aria-label="Close" data-ja-label="閉じる"></button>')).toEqual([]);
});

test("the names that types export are found, also through other files", () => {
  const files = {
    "index.d.ts":
      'export * from "./a/b.d.ts";\nexport type { C, D as E } from "./c.d.ts";\n/** export class No */\nexport declare function f(): void;',
    "a/b.d.ts": "export interface B {}\ndeclare const hidden: 1;",
  };
  expect(exportedNames("index.d.ts", reader(files))).toEqual(["B", "C", "E", "f"]);
});
