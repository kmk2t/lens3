import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, test } from "vitest";
import { changedFiles, FULL_JOBS, JOBS, skippedJobs, unrelated } from "./changed-jobs.mjs";

const jobs = (...files) => JOBS.filter((job) => !unrelated(files).includes(job));

test("only documents: none of the heavy jobs", () => {
  assert.deepEqual(jobs("CHANGELOG.md", "CONTRIBUTING.md", "SECURITY.md", "LICENSE"), []);
});

test("the README: the tests of the crates, which compile its Rust examples", () => {
  assert.deepEqual(jobs("README.md"), ["test"]);
  assert.deepEqual(jobs("README.ja.md", "CONTRIBUTING.md"), ["test"]);
});

test("only the web part: types and build", () => {
  assert.deepEqual(jobs("packages/viewer/src/index.ts"), ["web"]);
  assert.deepEqual(
    jobs("packages/app/index.html", "tests/app.spec.ts", "bench/run.mjs", "CHANGELOG.md"),
    ["web"],
  );
  assert.deepEqual(jobs("tsconfig.json"), ["web"]);
});

test("Rust: everything", () => {
  assert.deepEqual(jobs("crates/core/src/lib.rs"), JOBS);
  assert.deepEqual(jobs("importers/fbx/src/lib.rs"), JOBS);
  assert.deepEqual(jobs("fixtures/tube.fbx"), JOBS);
  assert.deepEqual(jobs("README.md", "packages/app/src/main.ts", "crates/uri/src/lib.rs"), JOBS);
});

test("only the Mac app: its own job", () => {
  assert.deepEqual(jobs("apps/desktop/src/main.rs"), ["desktop"]);
  assert.deepEqual(jobs("apps/desktop/src/blender.py", "packages/app/src/main.ts"), [
    "web",
    "desktop",
  ]);
});

test("only the site: its own job, and with the guides the web part, which runs their code", () => {
  assert.deepEqual(jobs("demo/src/main.ts", "demo/bun.lock", "demo/README.md"), ["demo"]);
  assert.deepEqual(jobs("demo/docs/edit.md"), ["web", "demo"]);
  assert.deepEqual(jobs("demo/docs/ja/edit.md", "demo/site/site.css"), ["web", "demo"]);
});

test("dependencies: what uses them", () => {
  assert.deepEqual(jobs("package.json", "bun.lock"), ["web"]);
  assert.deepEqual(jobs("packages/app/package.json", "bun.lock"), ["web"]);
  assert.deepEqual(jobs("THIRD_PARTY_NOTICES"), ["web"]);
  assert.deepEqual(jobs("Cargo.lock"), JOBS);
  assert.deepEqual(jobs("Cargo.toml"), JOBS);
  assert.deepEqual(jobs("apps/desktop/Cargo.toml"), JOBS);
});

test("the workflows, the setup, the tools and this script: everything", () => {
  for (const file of [
    ".github/workflows/ci.yml",
    ".github/workflows/cache.yml",
    ".github/actions/setup/action.yml",
    "mise.toml",
    "mise.lock",
    "scripts/build-wasm.mjs",
    "scripts/changed-jobs.mjs",
  ]) {
    assert.deepEqual(jobs(file), JOBS, file);
    assert.deepEqual(jobs("README.md", file), JOBS, file);
  }
});

test("a file that no rule knows, or no list: everything", () => {
  assert.deepEqual(jobs("new-folder/file.ts"), JOBS);
  assert.deepEqual(jobs("crates/core/README.md"), JOBS);
  assert.deepEqual(jobs("LICENSE.txt"), JOBS);
  assert.deepEqual(jobs(), JOBS);
  assert.deepEqual(unrelated(null), []);
});

test("only a pull request skips by its files, and a full run skips nothing", () => {
  const files = () => ["CHANGELOG.md"];
  const never = () => assert.fail("asks for the files");
  assert.deepEqual(skippedJobs({ event: "pull_request", full: false, files }), [
    ...JOBS,
    ...FULL_JOBS,
  ]);
  assert.deepEqual(skippedJobs({ event: "push", full: false, files: never }), FULL_JOBS);
  assert.deepEqual(skippedJobs({ event: "schedule", full: false, files: never }), FULL_JOBS);
  assert.deepEqual(skippedJobs({ event: "pull_request", full: true, files: never }), []);
  assert.deepEqual(skippedJobs({ event: "push", full: true, files: never }), []);
});

describe("the list of git", () => {
  let folder;
  const git = (...args) =>
    execFileSync(
      "git",
      ["-c", "user.name=test", "-c", "user.email=test", "-c", "commit.gpgsign=false", ...args],
      { cwd: folder, stdio: "pipe" },
    );
  const commit = (message) => {
    git("add", "-A");
    git("commit", "--no-verify", "-m", message);
  };

  beforeEach(() => {
    folder = mkdtempSync(join(tmpdir(), "changed-jobs-"));
    git("init", "-b", "main");
    mkdirSync(join(folder, "crates"));
    writeFileSync(join(folder, "crates/notes.rs"), "// The same text before and after\n");
    commit("base");
    git("switch", "-c", "change");
    renameSync(join(folder, "crates/notes.rs"), join(folder, "NOTES.md"));
    writeFileSync(join(folder, "four 色.md"), "");
    commit("change");
  });
  afterEach(() => rmSync(folder, { recursive: true, force: true }));

  test("has the changes of the pull request without those of main, and both names of a move", () => {
    git("switch", "main");
    writeFileSync(join(folder, "main.txt"), "");
    commit("main");
    git("merge", "--no-ff", "--no-verify", "-m", "merge", "change");
    assert.deepEqual(changedFiles(folder).sort(), ["NOTES.md", "crates/notes.rs", "four 色.md"]);
  });

  test("is missing for a commit that is not a merge, and without a repository", () => {
    assert.equal(changedFiles(folder), null);
    rmSync(join(folder, ".git"), { recursive: true });
    assert.equal(changedFiles(folder), null);
  });
});

test("ci.yml: check needs every other job, and the jobs with a condition are those of the script", () => {
  const text = readFileSync(join(import.meta.dirname, "../.github/workflows/ci.yml"), "utf8");
  const parts = text.slice(text.indexOf("\njobs:\n")).split(/^ {2}([\w-]+):\n/m);
  const blocks = new Map();
  for (let i = 1; i < parts.length; i += 2) blocks.set(parts[i], parts[i + 1]);
  const check = blocks.get("check");
  blocks.delete("check");
  assert.deepEqual(/^ {4}needs: \[(.+)\]$/m.exec(check)[1].split(", "), [...blocks.keys()]);
  const conditions = new Map();
  for (const [name, block] of blocks) {
    const condition = /^ {4}if: (.+)$/m.exec(block)?.[1];
    if (condition) conditions.set(name, condition);
  }
  assert.deepEqual([...conditions.keys()], [...JOBS, ...FULL_JOBS]);
  for (const [name, condition] of conditions) {
    assert.equal(condition, `\${{ !contains(fromJSON(needs.changes.outputs.skip), '${name}') }}`);
  }
});
