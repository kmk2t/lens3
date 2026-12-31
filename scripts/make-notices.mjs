// Writes THIRD_PARTY_NOTICES: the licenses of the code that ends up in the page and in the Mac app.
//   node scripts/make-notices.mjs           writes the file
//   node scripts/make-notices.mjs --check   fails when the file is not what it would write
//   node scripts/make-notices.mjs --package   writes the one of the package for npm, which has less in it.
//     It is called NOTICE there: tools that collect the licenses of packages look for that name.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { cad } from "./importers.mjs";

const root = join(import.meta.dirname, "..");
const cargo = (...args) =>
  execFileSync("cargo", args, { cwd: root, encoding: "utf8", maxBuffer: 2 ** 28 });
// The names of the authors stay, their mail addresses are left out.
const read = (path) =>
  readFileSync(path, "utf8")
    .replaceAll("\r\n", "\n")
    .replace(/ *<[^<>\s]+@[^<>\s]+>/g, "")
    .trim();

const metadata = JSON.parse(cargo("metadata", "--format-version", "1", "--locked"));
const crates = new Map(metadata.packages.map((p) => [`${p.name} v${p.version}`, p]));

/** The crates of others that are linked into `names`, without the ones that only the build runs */
function linked(target, ...names) {
  const tree = cargo(
    ...["tree", "--locked", "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}"],
    ...["--target", target, ...names.flatMap((n) => ["-p", n])],
  );
  return tree
    .split("\n")
    .map((line) => crates.get(line.split(" ").slice(0, 2).join(" ")))
    .filter((p) => p?.source);
}

/** The files with the license of a crate. Of a choice, MIT is taken when it is there, and never the GPL. */
function texts(p) {
  const dir = dirname(p.manifest_path);
  const files = readdirSync(dir, { withFileTypes: true })
    .filter((f) => /^(licen[sc]e|copying|notice|unlicense)/i.test(f.name))
    .flatMap((f) =>
      f.isDirectory() ? readdirSync(join(dir, f.name)).map((n) => join(f.name, n)) : f.name,
    );
  const notices = files.filter((f) => /^notice/i.test(f));
  const licenses = files.filter((f) => !notices.includes(f));
  const choice = /\bOR\b|\//.test(p.license);
  const mit = licenses.filter((f) => /mit/i.test(f));
  const free = licenses.filter((f) => !/gpl/i.test(f));
  const taken = !choice ? licenses : mit.length ? mit : free;
  return [...taken, ...notices].map((f) => read(join(dir, f)));
}

const forPackage = process.argv.includes("--package");
const left = new Set(forPackage ? cad.map((n) => `lens3-import-${n}`) : []);

const parts = [];
const without = [];
const both = [
  ...linked(
    "wasm32-unknown-unknown",
    ...["lens3-web", "lens3-draco"],
    ...crates
      .values()
      .map((p) => p.name)
      .filter((n) => n.startsWith("lens3-import-") && !left.has(n)),
  ),
  ...(forPackage ? [] : linked("aarch64-apple-darwin", "lens3-desktop")),
];
for (const p of new Set(both)) {
  const name = `${p.name} ${p.version} (${p.license.replaceAll("/", " OR ")})`;
  const found = texts(p);
  if (found.length) for (const text of found) parts.push([name, text]);
  else without.push([name, p]);
}

const basis = join(root, "packages/viewer/vendor/basis");
parts.push(
  ["Basis Universal transcoder (Apache-2.0), changed as its file says", read(`${basis}/LICENSE`)],
  ["Zstandard, in the Basis Universal transcoder (BSD-3-Clause)", read(`${basis}/ZSTD-LICENSE`)],
  [
    "meshoptimizer, whose format crates/core/src/meshopt.rs reads (MIT)",
    read(join(root, "node_modules/meshoptimizer/LICENSE.md")),
  ],
);
const sysroot = execFileSync("rustc", ["--print", "sysroot"], { cwd: root, encoding: "utf8" });
const rust = join(sysroot.trim(), "share/doc/rust/licenses");
if (!existsSync(join(rust, "MIT.txt"))) throw new Error(`no licenses in the toolchain: ${rust}`);
parts.push(["The Rust standard library (MIT OR Apache-2.0)", read(join(rust, "MIT.txt"))]);

// Crates that have only the name of their license in the package
const standard = new Map();
for (const [name, p] of without) {
  const id = /\bMIT\b/.test(p.license) ? "MIT" : /Apache-2\.0/.test(p.license) ? "Apache-2.0" : "";
  if (!id) throw new Error(`no license text for ${name}`);
  const by = p.authors.map((a) => a.replace(/\s*<.*>/, "")).join(", ");
  standard.set(id, [...(standard.get(id) ?? []), by ? `${name}, by ${by}` : name]);
}
for (const [id, names] of standard) {
  for (const name of names) parts.push([name, read(join(rust, `${id}.txt`))]);
}

const byText = new Map();
for (const [name, text] of parts) byText.set(text, [...(byText.get(text) ?? []), name]);
const line = "=".repeat(80);
const out = `${[
  "lens3 contains code of these projects. Each list of names is followed by its license.",
  ...[...byText].map(
    ([text, names]) => `${line}\n${[...new Set(names)].sort().join("\n")}\n${line}\n\n${text}`,
  ),
].join("\n\n")}\n`;

const path = join(root, forPackage ? "packages/viewer/NOTICE" : "THIRD_PARTY_NOTICES");
if (!process.argv.includes("--check")) {
  writeFileSync(path, out);
  console.log(`${byText.size} licenses for ${new Set(parts.map(([n]) => n)).size} parts`);
} else if (!existsSync(path) || readFileSync(path, "utf8") !== out) {
  console.error("THIRD_PARTY_NOTICES is out of date: bun run notices");
  process.exit(1);
}
