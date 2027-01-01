// Tries the package of build-package.mjs as others get it:  node scripts/try-package.mjs [--light]
// An empty project outside of this repository gets the .tgz and nothing else. The page of tests/package
// and the examples of the README have to pass tsc there, and Vite has to build the page with its defaults.
// With --serve <port> <port> it then serves the built page at the first, and `vite dev` at the second.
import { execFileSync } from "node:child_process";
import {
  copyFileSync,
  cpSync,
  globSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { basename, join } from "node:path";
import { build, createServer, preview } from "vite";
import { importers } from "./importers.mjs";

const root = join(import.meta.dirname, "..");
const { version } = JSON.parse(readFileSync(join(root, "packages/viewer/package.json"), "utf8"));
const light = process.argv.includes("--light") ? "light" : "";
const tgz = join(root, ".artifacts", light, `miru3d-${version}.tgz`);
const at = process.argv.indexOf("--serve");
const [builtPort, devPort] = at < 0 ? [] : process.argv.slice(at + 1, at + 3).map(Number);

const project = realpathSync(mkdtempSync(join(tmpdir(), "miru3d-package-")));
process.on("exit", () => rmSync(project, { recursive: true, force: true }));
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => process.exit());

cpSync(join(root, "tests/package"), project, { recursive: true });
copyFileSync(join(root, "tests/readme-examples.ts"), join(project, "readme-examples.ts"));
cpSync(join(root, "fixtures"), join(project, "public"), { recursive: true });
copyFileSync(join(root, "fixtures/quad.glb"), join(project, "public/model.glb"));
writeFileSync(join(project, "package.json"), '{ "private": true, "type": "module" }\n');
const options = { cwd: project, stdio: "inherit" };
execFileSync("npm", ["install", "--offline", "--no-audit", "--no-fund", tgz], options);

for (const how of [[], ["--module", "node16", "--moduleResolution", "node16"]])
  execFileSync(join(root, "node_modules/.bin/tsc"), ["-p", project, ...how], options);
console.log("OK the types");

// Vite writes into the object that it gets, so each call has one of its own.
const config = (more) => ({ root: project, configFile: false, logLevel: "warn", ...more });
await build(config());
const modules = ["miru3d_web", "miru3d_draco", "basis_transcoder", ...importers];
const built = globSync("dist/assets/*.wasm", { cwd: project });
if (built.length !== modules.length) {
  console.error(`NG the built page has other .wasm files than expected:\n${built.join("\n")}`);
  process.exit(1);
}
console.log(`OK the page, with ${built.length} .wasm files`);

const own = { outDir: join(project, "dist/glb"), emptyOutDir: true };
await build(config({ root: join(project, "glb"), base: "/glb/", publicDir: false, build: own }));
const parts = globSync("dist/glb/assets/*", { cwd: project }).map((path) => basename(path));
if (parts.some((name) => !/^(index|miru3d_web_bg|tga|image-size|hdr)-/.test(name))) {
  console.error(`NG the page with only GLB has other files than expected:\n${parts.join("\n")}`);
  process.exit(1);
}
console.log("OK the page with only GLB");

if (builtPort && devPort) {
  const server = (port) => ({ port, strictPort: true });
  await (await createServer(config({ server: server(devPort) }))).listen();
  await preview(config({ preview: server(builtPort) }));
}
