// Puts target/miru3d.app together from the built page:  node scripts/build-app.mjs [--probe]
// It is signed only for this machine. Signing and notarizing for others are not done here.
import { execFileSync } from "node:child_process";
import { cpSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";
import { releaseEnv } from "./release-env.mjs";

const root = join(import.meta.dirname, "..");
const run = (cmd, args, env = process.env) =>
  execFileSync(cmd, args, { cwd: root, stdio: "inherit", env });
// With --probe, a script can drive the app (apps/desktop/src/probe.rs).
const probe = process.argv.includes("--probe");
const options = probe ? ["--features", "probe"] : ["--release"];
run(
  "cargo",
  ["build", "-q", "--locked", "-p", "miru3d-desktop", ...options],
  probe ? undefined : releaseEnv,
);

const app = join(root, "target/miru3d.app");
rmSync(app, { recursive: true, force: true });
mkdirSync(join(app, "Contents/MacOS"), { recursive: true });
cpSync(
  join(root, `target/${probe ? "debug" : "release"}/miru3d`),
  join(app, "Contents/MacOS/miru3d"),
);
cpSync(join(root, "apps/desktop/Info.plist"), join(app, "Contents/Info.plist"));
cpSync(join(root, "packages/app/dist"), join(app, "Contents/Resources/app"), { recursive: true });
const assets = join(app, "Contents/Resources/app/assets");
for (const name of readdirSync(assets).filter((n) => n.endsWith(".wasm"))) {
  const bytes = readFileSync(join(assets, name));
  if (bytes.length < 1 << 20 || bytes.length > 1 << 30) continue;
  writeFileSync(join(assets, `${name}.gz`), gzipSync(bytes, { level: 9 }));
  rmSync(join(assets, name));
}
run("codesign", ["--force", "--sign", "-", app]);
console.log(app);
