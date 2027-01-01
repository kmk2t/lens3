// Checks that the license of every package miru3d is built with is in license-allowlist.json, or is an
// exception with a reason there:  node scripts/check-licenses.mjs
// With a folder that has a bun.lock of its own, only its npm packages:  node scripts/check-licenses.mjs demo
// npm packages: all the installed ones, also devDependencies, because a build bundles those too.
// Crates: the ones for the Mac app and for WebAssembly, also build dependencies and tests.
// The name of an exception that ends with "-*" stands for every package whose name starts with what
// is before the "*".
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

function namesMatch(pattern, name) {
  return pattern.endsWith("-*") ? name.startsWith(pattern.slice(0, -1)) : pattern === name;
}

// An SPDX expression: AND binds tighter than OR, and parentheses group. "<id> WITH <exception>" is allowed
// only when the allowlist has it whole. An expression that does not parse is not allowed.
export function isAllowed(expression, allowed) {
  const tokens = expression.match(/\(|\)|[^\s()]+/g) ?? [];
  let at = 0;
  const atom = () => {
    const token = tokens[at++];
    if (token === "(") {
      const value = or();
      if (tokens[at++] !== ")") throw new Error("no )");
      return value;
    }
    if (
      token === undefined ||
      token === ")" ||
      token === "AND" ||
      token === "OR" ||
      token === "WITH"
    ) {
      throw new Error(`unexpected ${token}`);
    }
    if (tokens[at] === "WITH") {
      at += 1;
      const exception = tokens[at++];
      if (exception === undefined || ["(", ")", "AND", "OR", "WITH"].includes(exception)) {
        throw new Error("no exception after WITH");
      }
      return allowed.has(`${token} WITH ${exception}`);
    }
    return allowed.has(token);
  };
  const and = () => {
    let value = atom();
    while (tokens[at] === "AND") {
      at += 1;
      value = atom() && value;
    }
    return value;
  };
  const or = () => {
    let value = and();
    while (tokens[at] === "OR") {
      at += 1;
      value = and() || value;
    }
    return value;
  };
  try {
    const value = or();
    return at === tokens.length && value;
  } catch {
    return false;
  }
}

// licenses: { "<SPDX expression>": [{ name, versions }] } (the shape of both pnpm and bun).
export function licenseProblems({ allow, exceptions = [] }, licenses) {
  const problems = [];
  for (const e of exceptions) {
    if (!e.name || !e.license || !e.reason) {
      problems.push(`an exception needs a name, a license and a reason: ${JSON.stringify(e)}`);
    }
  }
  const allowed = new Set(allow);
  let total = 0;
  for (const [license, packages] of Object.entries(licenses)) {
    for (const pkg of packages) {
      total += 1;
      if (isAllowed(license, allowed)) continue;
      if (exceptions.some((e) => namesMatch(e.name, pkg.name) && e.license === license)) continue;
      problems.push(
        `${pkg.name}@${(pkg.versions ?? [pkg.version]).join(", ")}: ${license} is not on the allowlist`,
      );
    }
  }
  return { problems, total };
}

// The output of cargo metadata in the shape above. Crates without a source are the ones of this repo.
export function crateLicenses({ packages, resolve: { nodes } }) {
  const used = new Set(nodes.map((n) => n.id));
  const licenses = {};
  for (const { id, name, version, license, source } of packages) {
    if (source === null || !used.has(id)) continue;
    // Older crates write "MIT/Apache-2.0" and mean OR.
    const key = license?.replaceAll("/", " OR ") ?? "no license";
    licenses[key] ??= [];
    licenses[key].push({ name, versions: [version] });
  }
  return licenses;
}

const TARGETS = ["aarch64-apple-darwin", "x86_64-apple-darwin", "wasm32-unknown-unknown"];

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
  const allowlist = JSON.parse(readFileSync(resolve(root, "license-allowlist.json"), "utf8"));
  const folder = process.argv[2];
  const cwd = resolve(root, folder ?? ".");
  const read = (cmd, args) =>
    JSON.parse(execFileSync(cmd, args, { cwd, encoding: "utf8", maxBuffer: 2 ** 26 }));
  const targets = TARGETS.flatMap((t) => ["--filter-platform", t]);
  const metadata = ["metadata", "--format-version", "1", "--locked", "--all-features", ...targets];
  const found = {
    npm: read("bun", ["pm", "licenses", "--json"]),
    ...(!folder && { cargo: crateLicenses(read("cargo", metadata)) }),
  };
  for (const [kind, licenses] of Object.entries(found)) {
    const { problems, total } = licenseProblems(allowlist, licenses);
    // Nothing found means that the list could not be read, not that all is well.
    if (total === 0) problems.push("no packages found");
    for (const p of problems) console.error(`NG ${kind}: ${p}`);
    if (problems.length > 0) process.exitCode = 1;
    else console.log(`OK the licenses of ${total} ${kind} packages`);
  }
}
