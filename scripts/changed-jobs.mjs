// Tells which jobs of ci.yml a run may skip, as "skip=<JSON>" in GITHUB_OUTPUT:  node scripts/changed-jobs.mjs
// A pull request skips what has nothing to do with the files it changes. The comment above the jobs in
// ci.yml has the table. A file that no rule knows runs everything, and so does a list that cannot be read.
import { execFileSync } from "node:child_process";
import { appendFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

export const JOBS = ["web", "clippy", "clippy-wasm", "test", "desktop", "demo"];
export const FULL_JOBS = ["size", "browser"];

// The first rule that fits a file counts.
const RULES = [
  [/(^|\/)Cargo\.toml$/, JOBS],
  // Its Rust examples are compiled with the tests of the crates.
  [/^README[^/]*\.md$/, ["test"]],
  [/^([^/]+\.md|LICENSE)$/, []],
  [/^(packages|tests|bench)\//, ["web"]],
  [
    /^(package\.json|bun\.lock|bunfig\.toml|tsconfig\.json|playwright\.config\.ts|THIRD_PARTY_NOTICES)$/,
    ["web"],
  ],
  // A test of the viewer runs the example of a guide.
  [/^demo\/docs\//, ["web", "demo"]],
  [/^demo\//, ["demo"]],
  [/^apps\/desktop\//, ["desktop"]],
];

export function unrelated(files) {
  if (!files?.length) return [];
  const related = new Set(
    files.flatMap((file) => RULES.find(([pattern]) => pattern.test(file))?.[1] ?? JOBS),
  );
  return JOBS.filter((job) => !related.has(job));
}

/** null when the files cannot be told */
export function changedFiles(cwd) {
  const git = (...args) => execFileSync("git", args, { cwd, encoding: "utf8", stdio: "pipe" });
  try {
    // GitHub checks out a merge, whose first parent is the base. Any other commit has no second one.
    git("rev-parse", "--verify", "HEAD^2");
    const list = git("diff", "--name-only", "--no-renames", "-z", "HEAD^1", "HEAD");
    return list.split("\0").filter(Boolean);
  } catch (error) {
    console.error(`No list of the changed files, so everything runs: ${error.message}`);
    return null;
  }
}

export function skippedJobs({ event, full, files }) {
  if (full) return [];
  return [...(event === "pull_request" ? unrelated(files()) : []), ...FULL_JOBS];
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { GITHUB_EVENT_NAME, GITHUB_OUTPUT, FULL } = process.env;
  const skip = skippedJobs({
    event: GITHUB_EVENT_NAME,
    full: FULL !== "false",
    files: () => {
      const files = changedFiles(process.cwd());
      for (const file of files ?? []) console.log(`  ${JSON.stringify(file)}`);
      return files;
    },
  });
  const line = `skip=${JSON.stringify(skip)}`;
  console.log(line);
  if (GITHUB_OUTPUT) appendFileSync(GITHUB_OUTPUT, `${line}\n`);
}
