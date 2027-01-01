// The environment for a release build with cargo: messages of a panic have the path of the source,
// and the folders of this machine must not be in the page or in the app.
import { homedir } from "node:os";
import { join } from "node:path";

const root = join(import.meta.dirname, "..");
const cargo = process.env.CARGO_HOME ?? join(homedir(), ".cargo");
// Of these, the last one that fits is used.
const flags = [
  `--remap-path-prefix=${homedir()}=/home`,
  `--remap-path-prefix=${root}=/miru3d`,
  `--remap-path-prefix=${cargo}=/cargo`,
];
export const releaseEnv = { ...process.env, CARGO_ENCODED_RUSTFLAGS: flags.join("\x1f") };
