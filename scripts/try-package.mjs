// Tries the package of build-package.mjs as others get it:  node scripts/try-package.mjs [--light]
// An empty project outside of this repository gets the .tgz and nothing else. The page of tests/package
// and the examples of the README have to pass tsc there, and Vite has to build the page with its defaults.
// With --serve <port> it then serves the built page at that port, and the one of `vite dev` at the next.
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
import { join } from "node:path";
import { build, createServer, preview } from "vite";
import { importers } from "./importers.mjs";

const root = join(import.meta.dirname, "..");
const { version } = JSON.parse(readFileSync(join(root, "packages/viewer/package.json"), "utf8"));
const light = process.argv.includes("--light") ? "light" : "";
const tgz = join(root, ".artifacts", light, `lens3-${version}.tgz`);
const at = process.argv.indexOf("--serve");
const port = at < 0 ? undefined : Number(process.argv[at + 1]);

const project = realpathSync(mkdtempSync(join(tmpdir(), "lens3-package-")));
process.on("exit", () => rmSync(project, { recursive: true, force: true }));
for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => process.exit());

cpSync(join(root, "tests/package"), project, { recursive: true });
copyFileSync(join(root, "tests/readme-examples.ts"), join(project, "readme-examples.ts"));
cpSync(join(root, "fixtures"), join(project, "public"), { recursive: true });
copyFileSync(join(root, "fixtures/quad.glb"), join(project, "public/model.glb"));
writeFileSync(join(project, "package.json"), '{ "private": true, "type": "module" }\n');
const options = { cwd: project, stdio: "inherit" };
execFileSync("npm", ["install", "--offline", "--no-audit", "--no-fund", tgz], options);

execFileSync(join(root, "node_modules/.bin/tsc"), ["-p", project], options);
console.log("OK the types");

const config = { root: project, configFile: false, logLevel: "warn" };
await build(config);
const built = globSync("dist/assets/*.wasm", { cwd: project });
// The core, Draco, the transcoder for KTX2, and every importer
if (built.length !== importers.length + 3) {
  console.error(`NG the built page has other .wasm files than expected:\n${built.join("\n")}`);
  process.exit(1);
}
console.log(`OK the page, with ${built.length} .wasm files`);

if (port) {
  const server = (port) => ({ port, strictPort: true });
  await (await createServer({ ...config, server: server(port + 1) })).listen();
  await preview({ ...config, preview: server(port) });
}
