// Checks what `vite build` made: every link of the site and its heading, the guides and the examples in
// both languages, and that the reference has every public name of the package.
// Run it with `node demo/scripts/check-site.mjs` after a build. It needs no browser.
import { existsSync, globSync, readFileSync } from "node:fs";
import { basename, dirname, join, posix } from "node:path";

/** The ids that GitHub gives headings, so that a link to a heading works there and on the site */
export function headingIds() {
  /** @type {Map<string, number>} */
  const used = new Map();
  return (/** @type {string} */ text) => {
    const slug = text
      .toLowerCase()
      .replace(/[^\p{L}\p{M}\p{N}\p{Pc} -]/gu, "")
      .replaceAll(" ", "-");
    let id = slug;
    while (used.has(id)) {
      const n = (used.get(slug) ?? 0) + 1;
      used.set(slug, n);
      id = `${slug}-${n}`;
    }
    used.set(id, 0);
    return id;
  };
}

/** Markdown without its blocks of code, where a # is no heading */
const withoutCode = (/** @type {string} */ markdown) => markdown.replace(/^```[\s\S]*?^```$/gm, "");
/** @param {string} markdown */
const headingsOf = (markdown) => [...withoutCode(markdown).matchAll(/^(#+) +(.+)$/gm)];

/**
 * The links that lead nowhere: to a page or a file that is not on the site, to a heading that the page
 * does not have, or to a file that is not in the repository.
 * @param {Iterable<string>} pages
 * @param {(path: string) => string | undefined} read a file of the site
 * @param {(path: string) => string | undefined} readRepo a file of the repository
 * @returns {string[]}
 */
export function brokenLinks(pages, read, readRepo = () => "") {
  const problems = [];
  for (const page of pages) {
    const html = read(page) ?? "";
    for (const [, href = ""] of html.matchAll(/\s(?:href|src|data-ja-href)="([^"]*)"/g)) {
      const [path = "", hash] = decodeURI(href).split("#");
      const file = /^https:\/\/github\.com\/kmk2t\/miru3d\/blob\/main\/(.+)$/.exec(path)?.[1];
      if (file) {
        const source = readRepo(file);
        const idOf = headingIds();
        if (source === undefined) problems.push(`${page}: ${href} is not in the repository`);
        else if (
          hash &&
          source &&
          !headingsOf(source).some(([, , text]) => idOf(text ?? "") === hash)
        )
          problems.push(`${page}: ${href} has no such heading`);
      }
      if (/^([a-z][\w+.-]*:|\/\/)/i.test(href)) continue;
      let target = path ? posix.join(posix.dirname(page), path) : page;
      if (target === "." || target === "./") target = "index.html";
      else if (target.endsWith("/")) target += "index.html";
      const found = read(target);
      if (found === undefined) problems.push(`${page}: ${href} is not on the site`);
      else if (hash && !found.includes(` id="${hash}"`))
        problems.push(`${page}: ${href} has no element with that id`);
    }
  }
  return problems;
}

/**
 * What differs between the two languages of a guide: they have the same headings, in their own words,
 * and the same number of blocks of code.
 * @param {string | undefined} en
 * @param {string | undefined} ja
 */
export function unpaired(en, ja) {
  if (en === undefined || ja === undefined) return ["is there in one language only"];
  const depths = (/** @type {string} */ text) =>
    headingsOf(text)
      .map(([, depth]) => depth)
      .join(" ");
  const codes = (/** @type {string} */ text) => text.match(/^```\w/gm)?.length ?? 0;
  return [
    ...(depths(en) === depths(ja) ? [] : ["has other headings in Japanese"]),
    ...(codes(en) === codes(ja) ? [] : ["has more or less code in Japanese"]),
  ];
}

/**
 * The English of a page that has no Japanese next to it
 * @param {string} html
 */
export function untranslated(html) {
  const body = html
    .replace(/<(script|style|svg|article|pre|title)\b[\s\S]*?<\/\1>/g, "")
    .replace(/<(\w+) lang="en">[\s\S]*?<\/\1>/g, "")
    .replace(/<!--[\s\S]*?-->/g, "");
  const words = /[a-z]{2}/i;
  const problems = [];
  for (const [, tag = "", attributes = "", text = ""] of body.matchAll(
    /<([a-z]\w*)((?:\s[^<>]*)?)>([^<]*)/g,
  )) {
    const own = /\sdata-ja=|\stranslate="no"|\slang="ja"/.test(attributes) || tag === "code";
    if (words.test(text) && !own) problems.push(text.trim());
    const label = /\saria-label="([^"]*)"/.exec(attributes)?.[1] ?? "";
    if (words.test(label) && label !== "GitHub" && !attributes.includes("data-ja-label="))
      problems.push(label);
  }
  return problems;
}

/**
 * The names that a file of types exports, with those that it passes on from other files
 * @param {string} file
 * @param {(file: string) => string} read
 * @returns {string[]}
 */
export function exportedNames(file, read) {
  const text = read(file).replace(/\/\*[\s\S]*?\*\//g, "");
  const names = new Set();
  for (const [, name] of text.matchAll(
    /^export (?:declare )?(?:abstract )?(?:class|function|const|interface|type|enum) (\w+)/gm,
  ))
    names.add(name);
  for (const [, list = ""] of text.matchAll(/^export (?:type )?\{([^}]*)\}/gm))
    for (const item of list.split(",").map((part) => part.trim().split(/\s+/).at(-1)))
      if (item) names.add(item);
  for (const [, from = ""] of text.matchAll(/^export \* from "([^"]+)"/gm))
    for (const name of exportedNames(posix.join(posix.dirname(file), from), read)) names.add(name);
  return [...names].sort();
}

if (import.meta.main) {
  const demo = join(import.meta.dirname, "..");
  const dist = join(demo, process.argv[2] ?? "dist");
  const reader = (/** @type {string} */ folder) => (/** @type {string} */ path) =>
    existsSync(join(folder, path)) ? readFileSync(join(folder, path), "utf8") : undefined;
  const [read, readDemo] = [reader(dist), reader(demo)];
  const pages = globSync("**/*.html", { cwd: dist }).sort();
  const problems = brokenLinks(pages, read, reader(join(demo, "..")));

  const guides = new Set(globSync("docs/{,ja/}*.md", { cwd: demo }).map((path) => basename(path)));
  for (const name of guides) {
    const found = unpaired(readDemo(`docs/${name}`), readDemo(`docs/ja/${name}`));
    problems.push(...found.map((what) => `docs/${name}: ${what}`));
    const page = name === "getting-started.md" ? "index.html" : name.replace(/md$/, "html");
    for (const folder of ["docs", "docs/ja"])
      if (!pages.includes(`${folder}/${page}`))
        problems.push(`${folder}/${page} is not on the site`);
  }

  const { EXAMPLES } = await import("../examples/list.ts");
  const listed = EXAMPLES.map(({ name }) => name);
  for (const name of globSync("examples/*/index.html", { cwd: demo }).map((p) =>
    basename(dirname(p)),
  ))
    if (!listed.includes(name)) problems.push(`examples/${name} is not in list.ts`);
  for (const { name, title, about, guide } of EXAMPLES) {
    for (const file of ["index.html", "main.ts", "preview.webp"])
      if (!existsSync(join(demo, "examples", name, file)))
        problems.push(`examples/${name} has no ${file}`);
    if (![title.en, title.ja, about.en, about.ja].every((text) => text.trim()))
      problems.push(`examples/${name} has no text in one of the languages`);
    if (!guides.has(`${guide}.md`)) problems.push(`examples/${name}: there is no guide ${guide}`);
  }
  for (const page of pages)
    for (const text of untranslated(read(page) ?? ""))
      if (!/<html[^>]* data-fixed/.test(read(page) ?? ""))
        problems.push(`${page}: there is no Japanese for "${text}"`);

  const types = (/** @type {string} */ file) =>
    readFileSync(
      join(demo, "node_modules/miru3d/dist/js", file.replace(/(\.d\.ts|\.js)$/, ".d.ts")),
      "utf8",
    );
  const entries = { miru3d: "index.js", edit: "edit/index.js" };
  const counts = Object.entries(entries).map(([page, file]) => {
    const names = exportedNames(file, types);
    const html = read(`docs/reference/${page}.html`) ?? "";
    for (const name of names)
      if (!html.includes(`<h3 id="${name.toLowerCase()}"`))
        problems.push(`docs/reference/${page}.html does not have ${name}`);
    return `${names.length} names of ${page}`;
  });

  if (problems.length) {
    console.error(problems.join("\n"));
    console.error(`\n${problems.length} problems on the site`);
    process.exit(1);
  }
  console.log(
    `The site is fine: ${pages.length} pages, ${guides.size} guides, ${listed.length} examples, ${counts.join(", ")}`,
  );
}
