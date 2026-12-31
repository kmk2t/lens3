// Makes the package for npm from packages/viewer and the WASM in its pkg:  node scripts/build-package.mjs
// It is written to .artifacts, and has everything except the CAD formats. With --light it takes the
// large WASM of build-wasm.mjs --light, and is written to .artifacts/light: that is only for the tests.
import { execFileSync } from "node:child_process";
import {
  copyFileSync,
  cpSync,
  existsSync,
  globSync,
  mkdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { basename, join, relative } from "node:path";
import { cad, importers } from "./importers.mjs";

/** Of the .tgz */
const LIMIT = 4_000_000;

const root = join(import.meta.dirname, "..");
const viewer = join(root, "packages/viewer");
const dist = join(viewer, "dist");
const js = join(dist, "js");
const light = process.argv.includes("--light");
const out = join(root, ".artifacts", light ? "light" : "");
const run = (cmd, args, cwd = root) => execFileSync(cmd, args, { cwd, encoding: "utf8" });
const fail = (message) => {
  console.error(`NG ${message}`);
  process.exit(1);
};

rmSync(dist, { recursive: true, force: true });
execFileSync(join(root, "node_modules/.bin/tsc"), ["-p", join(viewer, "tsconfig.package.json")], {
  stdio: "inherit",
});

// Not a single file for CAD, and nothing that asks for one
for (const name of cad) {
  for (const file of globSync(`importers/${name}.*`, { cwd: js })) rmSync(join(js, file));
}
writeFileSync(join(js, "cad.js"), "// This package has no CAD formats.\nexport default [];\n");

// tsc changes the names of the files in the imports of a script, but not in the URLs of the workers,
// and not in declarations.
for (const file of globSync("**/*.{js,d.ts}", { cwd: js })) {
  const path = join(js, file);
  const code = readFileSync(path, "utf8")
    .replace(/(new URL\("\.\/[\w.-]+\.worker)\.ts"/g, '$1.js"')
    .replace(/(\b(?:from |import\()"\.{1,2}\/[\w./-]+)\.ts"/g, '$1.js"');
  if (/["']\.{1,2}\/[^"']*\.ts["']/.test(code)) fail(`${file} still asks for a .ts file`);
  writeFileSync(path, code);
}

// From dist/js they are where they are from src: ../pkg and ../vendor.
mkdirSync(join(dist, "pkg"));
for (const name of ["web", "draco", ...importers.map((n) => `import_${n}`)]) {
  for (const end of [".js", ".d.ts", "_bg.wasm"]) {
    const file = `lens3_${name}${end}`;
    const from = join(viewer, "pkg", file);
    if (!existsSync(from)) fail(`there is no pkg/${file}: build the WASM first`);
    const to = join(dist, "pkg", file);
    if (end !== ".d.ts") copyFileSync(from, to);
    // Many projects have no types for `using` yet, and tsc would fail there.
    else writeFileSync(to, readFileSync(from, "utf8").replace(/^ *\[Symbol\.dispose\].*\n/gm, ""));
  }
}
cpSync(join(viewer, "vendor"), join(dist, "vendor"), { recursive: true });
copyFileSync(join(root, "LICENSE"), join(viewer, "LICENSE"));
run("node", ["scripts/make-notices.mjs", "--package"]);

mkdirSync(out, { recursive: true });
const args = ["pack", "--json", "--ignore-scripts", "--pack-destination", out];
const packed = JSON.parse(run("npm", args, viewer));
const { filename, files, size, unpackedSize } = Array.isArray(packed)
  ? packed[0]
  : Object.values(packed)[0];
const own = new RegExp(`(^|_)(${cad.join("|")})(\\.|_bg\\.)`);
for (const { path } of files) {
  if (path.startsWith("dist/") && own.test(basename(path))) fail(`${path} is for CAD`);
  if (/(?<!\.d)\.ts$/.test(path)) fail(`${path} is the source`);
}
const mb = (n) => `${(n / 1e6).toFixed(2)} MB`;
console.log(
  `${relative(root, join(out, basename(filename)))}: ${files.length} files, ${mb(unpackedSize)}, packed ${mb(size)}`,
);
if (!light && size > LIMIT) fail(`packed, it may have ${mb(LIMIT)}: is this the light WASM?`);
