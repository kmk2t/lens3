// Builds the WASM modules into packages/viewer/pkg:  node scripts/build-wasm.mjs
// With --light they are ready much sooner and are larger, which is enough for the tests.
// With --clippy it checks them instead.
import { execFile, execFileSync } from "node:child_process";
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
async function finish(name) {
  const file = name.replaceAll("-", "_");
  await start("wasm-bindgen", [
    ...["--target", "web", "--out-dir", out],
    `target/${target}/${profile}/${file}.wasm`,
  ]);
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
// wasm-opt uses all cores by itself, and much memory.
const atOnce = light ? 4 : 1;
const left = modules.values();
const work = async () => {
  for (const name of left) await finish(name);
};
await Promise.all(Array.from({ length: atOnce }, work));
