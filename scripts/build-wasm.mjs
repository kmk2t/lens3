// Builds the WASM modules into packages/viewer/pkg:  node scripts/build-wasm.mjs
// With --light they are ready much sooner and are larger, which is enough for the tests.
// With --clippy it checks them instead.
import { execFile, execFileSync } from "node:child_process";
import { statSync } from "node:fs";
import { join } from "node:path";
import { promisify } from "node:util";
import { releaseEnv } from "./release-env.mjs";

const root = join(import.meta.dirname, "..");
const run = (cmd, args, env = process.env) =>
  execFileSync(cmd, args, { cwd: root, stdio: "inherit", env });
const start = async (cmd, args) => {
  const { stderr } = await promisify(execFile)(cmd, args, { cwd: root });
  process.stderr.write(stderr);
};
const ask = (args) => execFileSync("rustc", args, { cwd: root, encoding: "utf8" });
const target = "wasm32-unknown-unknown";
const cad = [
  "step",
  "iges",
  "3dm",
  "freecad",
  "solidworks",
  "fusion",
  "inventor",
  "catia",
  "nx",
  "solidedge",
  "creo",
];
const importers = [
  "mesh",
  "fbx",
  "usd",
  "dae",
  "3mf",
  "bvh",
  "vox",
  "3ds",
  "mmd",
  "points",
  "splat",
  "off",
  "amf",
  "x3d",
  "abc",
  ...cad,
];
const modules = ["lens3-web", "lens3-draco", ...importers.map((n) => `lens3-import-${n}`)];
const out = "packages/viewer/pkg";

// ufbx is C. The `ar` of macOS cannot index WASM, so the one that comes with Rust does. There is no
// C library: importers/fbx/src/libc.rs has what ufbx needs. The rest leaves out what is not used.
const without = [
  ...["LIBC", "STDIO", "SUBDIVISION", "TESSELLATION", "GEOMETRY_CACHE", "SCENE_EVALUATION"],
  ...["SKINNING_EVALUATION", "INDEX_GENERATION", "FORMAT_OBJ"],
];
const host = /^host: (.+)$/m.exec(ask(["-vV"]))[1];
const llvmAr = join(ask(["--print", "sysroot"]).trim(), "lib/rustlib", host, "bin/llvm-ar");
const env = {
  ...releaseEnv,
  AR_wasm32_unknown_unknown: llvmAr,
  CFLAGS_wasm32_unknown_unknown: ["-ffreestanding", ...without.map((n) => `-DUFBX_NO_${n}`)].join(
    " ",
  ),
};

const crates = modules.flatMap((name) => ["-p", name]);
if (process.argv.includes("--clippy")) {
  run(
    "cargo",
    ["clippy", "-q", "--locked", "--target", target, ...crates, "--", "-D", "warnings"],
    env,
  );
  process.exit();
}
const light = process.argv.includes("--light");
const profile = light ? "light" : "release";
run("cargo", ["build", "-q", "--locked", "--profile", profile, "--target", target, ...crates], env);
const built = (file) => `target/${target}/${profile}/${file}.wasm`;
async function finish(file) {
  await start("wasm-bindgen", ["--target", "web", "--out-dir", out, built(file)]);
  if (light) return;
  // Only features that every browser with WebGL2 and module workers has.
  const features = [
    "--mvp-features",
    "--enable-bulk-memory",
    "--enable-sign-ext",
    "--enable-mutable-globals",
    "--enable-nontrapping-float-to-int",
    "--enable-reference-types",
    "--enable-multivalue",
  ];
  const wasm = `${out}/${file}_bg.wasm`;
  await start("wasm-opt", [
    ...["-Oz", ...features, "--strip-debug", "--strip-producers"],
    ...["-o", wasm, wasm],
  ]);
}
// wasm-bindgen takes about 70 times the size of a module in memory, 9 GB for the largest light one. So
// many go at once as fit in 12 GB. wasm-opt uses all cores by itself, so those go one by one.
const room = light ? 165 * 2 ** 20 : 0;
const busy = new Set();
let used = 0;
for (const name of modules) {
  const file = name.replaceAll("-", "_");
  const { size } = statSync(join(root, built(file)));
  while (busy.size > 0 && used + size > room) await Promise.race(busy);
  used += size;
  const job = finish(file).finally(() => {
    used -= size;
    busy.delete(job);
  });
  busy.add(job);
}
await Promise.all(busy);
