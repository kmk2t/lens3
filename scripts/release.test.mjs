import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { afterEach, beforeEach, describe, test } from "vitest";
import { sectionOrUnreleased } from "./changelog-section.mjs";

const read = (path) => readFileSync(join(import.meta.dirname, "..", path), "utf8");
const release = read(".github/workflows/release.yml");
const publish = read(".github/workflows/publish.yml");

function jobs(workflow) {
  const parts = workflow.slice(workflow.indexOf("\njobs:\n")).split(/^ {2}([\w-]+):\n/m);
  const found = {};
  for (let i = 1; i < parts.length; i += 2) found[parts[i]] = parts[i + 1];
  return found;
}

function script(job, name) {
  const step = job.split(/^ {6}- /m).find((text) => text.startsWith(`name: ${name}\n`));
  return step.split(/^ {8}run: \|\n/m)[1].replace(/^ {10}/gm, "");
}

test("the version in the repository is 0.0.0, since the tag has the one of a release", () => {
  assert.equal(JSON.parse(read("packages/viewer/package.json")).version, "0.0.0");
  assert.match(read("bun.lock"), /"name": "miru3d",\n\s+"version": "0\.0\.0",/);
});

test("both workflows start only by workflow_dispatch", () => {
  for (const workflow of [release, publish]) {
    const on = /^on:\n((?: .*\n|\n)+)/m.exec(workflow)[1];
    assert.deepEqual(on.match(/^ {2}\w+/gm), ["  workflow_dispatch"]);
  }
});

test("each job may write only what it has to", () => {
  const writes = (workflow) =>
    Object.entries(jobs(workflow)).flatMap(([name, job]) =>
      [...job.matchAll(/^ {6}([\w-]+): write$/gm)].map(([, scope]) => `${name} ${scope}`),
    );
  assert.deepEqual(writes(release), ["tag contents", "tag actions"]);
  assert.deepEqual(writes(publish), ["publish id-token", "release contents"]);
  for (const workflow of [release, publish]) {
    assert.match(workflow, /^permissions:\n {2}contents: read\n\n/m);
    assert.doesNotMatch(workflow, /NPM_TOKEN|NODE_AUTH_TOKEN|write-all/);
  }
});

test("a release runs the full CI before the tag, and publishes only from a tag", () => {
  const { ci, tag } = jobs(release);
  assert.match(
    ci,
    /needs: guard\n {4}uses: \.\/\.github\/workflows\/ci\.yml\n.*\n {6}full: true\n/,
  );
  assert.match(tag, /^ {4}needs: ci$/m);
  const { pack, publish: npm } = jobs(publish);
  assert.match(pack, /^ {4}if: startsWith\(github\.ref, 'refs\/tags\/v'\)$/m);
  assert.match(npm, /^ {4}needs: pack$/m);
});

describe("the steps", () => {
  const sha = "a".repeat(40);
  let folder;
  beforeEach(() => {
    folder = mkdtempSync(join(tmpdir(), "release-"));
  });
  afterEach(() => rmSync(folder, { recursive: true, force: true }));

  function run(step, program, prints, env) {
    writeFileSync(join(folder, "prints"), prints);
    writeFileSync(join(folder, program), `#!/bin/sh\ncat "${folder}/prints"\n`, { mode: 0o755 });
    writeFileSync(join(folder, "output"), "");
    const { status } = spawnSync("bash", ["-e", "-c", step], {
      cwd: folder,
      env: {
        PATH: folder + delimiter + process.env.PATH,
        RUNNER_TEMP: folder,
        GITHUB_OUTPUT: join(folder, "output"),
        GITHUB_STEP_SUMMARY: join(folder, "summary"),
        GITHUB_REPOSITORY: "kmk2t/miru3d",
        GITHUB_SHA: sha,
        ...env,
      },
    });
    return { status, output: readFileSync(join(folder, "output"), "utf8") };
  }

  test("the next tag", () => {
    const step = script(jobs(release).tag, "Pick the next tag");
    const next = (tags, bump = "patch") =>
      run(step, "gh", tags.map((tag) => `${tag}\n`).join(""), { BUMP: bump, DRY_RUN: "true" });
    const is = (tag, existing = "") => ({
      status: 0,
      output: `tag=${tag}\nexisting=${existing}\n`,
    });
    assert.deepEqual(next([]), is("v0.0.1"));
    assert.deepEqual(next([], "major"), is("v0.0.1"));
    assert.deepEqual(next(["1 v0.0.9", "2 v0.0.10", "3 v0.0.2"]), is("v0.0.11"));
    assert.deepEqual(next(["1 v0.1.9"], "minor"), is("v0.2.0"));
    assert.deepEqual(next(["1 v0.1.9"], "major"), is("v1.0.0"));
    assert.deepEqual(next(["1 v0.0.1", `${sha} v0.0.2`]), is("v0.0.3", "v0.0.2"));
    assert.equal(next(["1 v0.0.1"], "v9.9.9").status, 1);
  });

  test("the version of a tag", () => {
    const step = script(jobs(publish).pack, "Write the version of the tag into package.json");
    const version = (TAG) => run(step, "mise", "", { TAG });
    assert.deepEqual(version("v1.20.3"), { status: 0, output: "version=1.20.3\n" });
    for (const tag of ["v1.2", "v1.2.3-rc.1", "vpatch", "v1.2.3 4"]) {
      assert.deepEqual(version(tag), { status: 1, output: "" }, tag);
    }
  });
});

describe("the notes of a release", () => {
  const changelog =
    "# Changelog\n\n## Unreleased\n\n- New\n\n## [0.0.10] - 2027-01-02\n\n- Ten\n\n## 0.0.1\n\n- One\n";

  test("are those of the version, or else what is not released", () => {
    assert.equal(sectionOrUnreleased(changelog, "0.0.10"), "- Ten");
    assert.equal(sectionOrUnreleased(changelog, "0.0.1"), "- One");
    assert.equal(sectionOrUnreleased(changelog, "0.0.11"), "- New");
    assert.equal(sectionOrUnreleased("## Unreleased\n\n- New\n\n## 0.0.2\n", "0.0.2"), "");
    assert.equal(sectionOrUnreleased("# Changelog\n", "0.0.2"), "");
  });

  test("are there for the first version", () => {
    assert.match(sectionOrUnreleased(read("CHANGELOG.md"), "0.0.1"), /miru3d\/glb/);
  });
});
