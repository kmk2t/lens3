// Writes the reference of the docs, as Markdown, from the types that the package has. Nothing in it is
// written by hand but the first lines of each page, so it cannot tell something else than the types.
import { globSync, readFileSync } from "node:fs";
import { basename, join, posix } from "node:path";
import { SITE } from "../site/bar.ts";
import { exportedNames } from "./check-site.mjs";

const types = join(import.meta.dirname, "../node_modules/miru3d/dist/js");
const read = (file: string) => readFileSync(join(types, file.replace(/\.js$/, ".d.ts")), "utf8");

export const REFERENCE = [
  {
    name: "miru3d",
    title: "miru3d",
    about: "The viewer: everything that `miru3d` exports.",
    file: "index.js",
  },
  {
    name: "edit",
    title: "miru3d/edit",
    about:
      "For changing a model that the viewer shows and saving it as a GLB: everything that `miru3d/edit` exports.",
    file: "edit/index.js",
  },
  {
    name: "glb",
    title: "miru3d/glb",
    about:
      "The viewer without the decoders and importers, for pages that show their own GLB files: what `miru3d/glb` exports.",
    file: "glb.js",
  },
  {
    name: "importers",
    title: "miru3d/importers",
    about: "What reads the formats besides glTF: one entry of the package for each.",
    file: "importers/all.js",
  },
];

interface Declaration {
  name: string;
  kind: string;
  /** Its comment */
  about: string;
  code: string;
  /** What the file takes from others, to tell what is not public */
  imported: readonly string[];
}

const plain = (comment: string) =>
  comment
    .replace(/^\s*\/\*\*\s?|\s*\*\/\s*$/g, "")
    .replace(/^\s*\* ?/gm, "")
    .trim();

/** Takes lines apart into statements with the comment before each. All of them start in column 0. */
function statements(text: string): { about: string; code: string }[] {
  const found: { about: string; code: string }[] = [];
  let about: string[] = [];
  let code: string[] = [];
  let inComment = false;
  let depth = 0;
  for (const line of text.split("\n")) {
    if (code.length === 0 && (inComment || /^\/\*\*/.test(line))) {
      if (!inComment) about = [];
      about.push(line);
      inComment = !line.includes("*/");
      continue;
    }
    if (code.length === 0 && !line.trim()) continue;
    code.push(line);
    const bare = line.replace(/\/\*.*?\*\/|"[^"]*"|^\s*\/?\*.*/g, "");
    depth += (bare.match(/[{([]/g)?.length ?? 0) - (bare.match(/[})\]]/g)?.length ?? 0);
    if (depth > 0 || !/[;}]\s*$/.test(line)) continue;
    found.push({ about: plain(about.join("\n")), code: code.join("\n") });
    [about, code, depth] = [[], [], 0];
  }
  return found;
}

/** What a file declares, and the files that it exports from */
function declarations(file: string, seen = new Set<string>()): Declaration[] {
  if (seen.has(file)) return [];
  seen.add(file);
  const text = read(file);
  const imported = [...text.matchAll(/^import (?:type )?\{([^}]*)\}/gm)].flatMap(([, list = ""]) =>
    list.split(",").map((name) => name.replace("type ", "").trim()),
  );
  const own = statements(text).flatMap(({ about, code }): Declaration[] => {
    const [, kind = "", name] =
      /^export (?:declare )?(class|function|const|interface|type) (\w+)/.exec(code) ?? [];
    return name ? [{ name, kind, about, code, imported }] : [];
  });
  const more = [...text.matchAll(/^export .*?from "([^"]+)";$/gm)].flatMap(([, from = ""]) =>
    declarations(posix.join(posix.dirname(file), from), seen),
  );
  return [...own, ...more];
}

const tidy = (code: string) =>
  code
    .replace(/^export (declare )?/, "")
    .replace(/^(\s+)/gm, (space) => space.replaceAll("    ", "  "));

/** The members of an interface or a class, without what is only for the package itself */
function members({ code, imported }: Declaration, names: readonly string[]) {
  const inner = code.slice(code.indexOf("{\n") + 2, code.lastIndexOf("}"));
  const internal = imported.filter((name) => !names.includes(name));
  return statements(inner.replace(/^ {4}/gm, "")).filter(
    ({ code }) =>
      !code.startsWith("#private") &&
      !internal.some((name) => new RegExp(`\\b${name}\\b`).test(code)),
  );
}
const KINDS = [
  { title: "Functions", of: ["function", "const"] },
  { title: "Classes", of: ["class"] },
  { title: "Types", of: ["interface", "type"] },
];
const fence = (code: string) => `\`\`\`ts\n${code}\n\`\`\``;
const inList = (text: string) => text.replace(/\n/g, "\n  ").replace(/^ +$/gm, "");

function entry(name: string, parts: readonly Declaration[], names: readonly string[]): string {
  const about = parts.map((part) => part.about).filter(Boolean);
  const of = (kinds: readonly string[]) => parts.filter((part) => kinds.includes(part.kind));
  const shapes = of(["class", "interface"]);
  const head = shapes.map(({ code }) => /extends (\w+)/.exec(code)?.[1]).find(Boolean);
  const list = shapes
    .sort((a, b) => a.kind.localeCompare(b.kind))
    .flatMap((part) => members(part, names))
    .map(({ about, code }) => `- ${inList(`${fence(tidy(code).replace(/;$/, ""))}\n\n${about}`)}`);
  const code = of(["function", "const", "type"]).map((part) => fence(tidy(part.code)));
  const used = names.filter(
    (other) =>
      other !== name &&
      parts.some((part) =>
        new RegExp(`\\b${other}\\b`).test(part.code.replace(/\/\*[\s\S]*?\*\//g, "")),
      ),
  );
  return [
    `### \`${name}\``,
    ...about,
    ...(head ? [`It is an \`${head}\`.`] : []),
    ...code,
    list.join("\n"),
    used.length ? `See also: ${used.map((n) => `[\`${n}\`](#${n.toLowerCase()})`).join(", ")}` : "",
  ]
    .filter(Boolean)
    .join("\n\n");
}

function everyName(file: string): string {
  const names = exportedNames(file, read);
  const found = Map.groupBy(
    declarations(file).filter(({ name }) => names.includes(name)),
    ({ name }) => name,
  );
  const lost = names.filter((name) => !found.has(name));
  if (lost.length) throw new Error(`reference.ts cannot read ${lost.join(", ")} of ${file}`);
  return KINDS.flatMap(({ title, of }) => {
    const group = [...found].filter(([, parts]) => {
      const isClass = parts.some(({ kind }) => kind === "class");
      return isClass ? title === "Classes" : of.includes(parts[0]?.kind ?? "");
    });
    return [`## ${title}`, ...group.map(([name, parts]) => entry(name, parts, names))];
  }).join("\n\n");
}

function importers(): string {
  const files = globSync("importers/*.d.ts", { cwd: types })
    .map((file) => basename(file, ".d.ts"))
    .filter((name) => !name.includes(".") && name !== "all" && name !== "run")
    .sort();
  const rows = files.map((name) => {
    const about = statements(read(`importers/${name}.js`)).find(({ about }) => about)?.about ?? "";
    return `| \`miru3d/importers/${name}\` | ${about.replace(/\s+/g, " ").replaceAll("|", "\\|")} |`;
  });
  return [
    `Each has an [\`Importer\`](${SITE}docs/reference/miru3d.html#importer) as its default export. \`miru3d/importers/all\` has the list of all of them. Give what you need to \`createViewer\` as \`importers\`.`,
    "## Entries",
    ["| Import | What it reads |", "| --- | --- |", ...rows].join("\n"),
  ].join("\n\n");
}

/** A page of the reference, as Markdown */
export function referenceOf(page: string): string {
  const found = REFERENCE.find(({ name }) => name === page);
  if (!found) throw new Error(`There is no reference of ${page}`);
  const { title, about, file, name } = found;
  let text: string;
  if (name === "importers") text = importers();
  else if (name === "glb") {
    const same = `${SITE}docs/reference/miru3d.html`;
    const names = exportedNames(file, read);
    text = `It has the same names as [\`miru3d\`](${same}):\n\n${names.map((n) => `- [\`${n}\`](${same}#${n.toLowerCase()})`).join("\n")}`;
  } else text = everyName(file);
  return `# ${title}\n\n${about}\n\n${text}\n`;
}
