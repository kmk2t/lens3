// Makes the reference of the crates with rustdoc, in target/doc. A warning, such as a link that leads
// nowhere, fails it.
//   node scripts/build-docs.mjs            every crate, and the Mac app on a Mac
//   node scripts/build-docs.mjs --site <folder>   the libraries only, copied there with a first page
import { execFileSync } from "node:child_process";
import { cpSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { importers } from "./importers.mjs";

const [flag, to] = process.argv.slice(2);
if (flag && (flag !== "--site" || !to)) throw new Error("usage: build-docs.mjs [--site <folder>]");
// What an earlier run left there would be copied too.
if (to) rmSync("target/doc", { recursive: true, force: true });

const app = to || process.platform !== "darwin" ? ["--exclude", "miru3d-desktop"] : [];
execFileSync("cargo", ["doc", "--no-deps", "--locked", "--workspace", "--all-features", ...app], {
  stdio: "inherit",
  env: { ...process.env, RUSTDOCFLAGS: "-D warnings" },
});

if (to) {
  rmSync(to, { recursive: true, force: true });
  cpSync("target/doc", to, { recursive: true });
  const link = (name) => `<li><a href="${name}/index.html"><code>${name}</code></a></li>`;
  const list = (names) => `<ul>\n${names.map(link).join("\n")}\n</ul>`;
  writeFileSync(
    join(to, "index.html"),
    `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>miru3d: the Rust crates</title>
<style>:root { color-scheme: light dark } body { font: 16px/1.6 system-ui; max-width: 40rem; margin: 2rem auto; padding: 0 1rem }</style>
<h1>miru3d: the Rust crates</h1>
<p>The crates are not on crates.io. This is the reference of what is on the main branch of
<a href="https://github.com/kmk2t/miru3d">the repository</a>.</p>
<h2>Turn a model into a GLB</h2>
${list(importers.map((name) => `miru3d_import_${name}`))}
<h2>Read and draw glTF</h2>
${list(["miru3d_core"])}
<h2>Behind them</h2>
${list(["glb_writer", "scene_writer", "packed_text", "splats", "uri", "meshopt", "memory", "web", "draco"].map((name) => `miru3d_${name}`))}
</html>
`,
  );
}
