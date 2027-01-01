// Builds the WASM modules into packages/viewer/pkg:  node scripts/build-wasm.mjs
// With --light they are ready much sooner and are larger, which is enough for the tests.
// With --clippy it checks them instead.
import { execFile, execFileSync } from "node:child_process";
import { join } from "node:path";
import { promisify } from "node:util";
import { importers } from "./importers.mjs";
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
const modules = ["miru3d-web", "miru3d-draco", ...importers.map((n) => `miru3d-import-${n}`)];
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
// wasm-opt uses all cores by itself, so the modules that it runs on go one by one.
const jobs = [];
for (const name of modules) {
  const job = finish(name.replaceAll("-", "_"));
  jobs.push(job);
  if (!light) await job;
}
await Promise.all(jobs);
