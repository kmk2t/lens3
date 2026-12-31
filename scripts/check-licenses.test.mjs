import assert from "node:assert/strict";
import { test } from "vitest";
import { crateLicenses, licenseProblems } from "./check-licenses.mjs";

const allowlist = {
  allow: ["MIT", "Apache-2.0"],
  exceptions: [{ name: "tool", license: "MPL-2.0", reason: "only a build tool" }],
};
const pkg = (name) => ({ name, versions: ["1.0.0"] });
const problems = (list, licenses) => licenseProblems(list, licenses).problems;

test("passes the allowed licenses and counts every package", () => {
  assert.deepEqual(
    licenseProblems(allowlist, { MIT: [pkg("a"), pkg("b")], "Apache-2.0": [pkg("c")] }),
    {
      problems: [],
      total: 3,
    },
  );
});

test("passes an OR with one allowed choice, and fails an AND with one license out of the allowlist", () => {
  assert.deepEqual(
    problems(allowlist, {
      "MIT OR GPL-3.0": [pkg("a")],
      "(MIT AND Apache-2.0)": [pkg("b")],
      "MIT AND GPL-3.0": [pkg("c")],
    }),
    ["c@1.0.0: MIT AND GPL-3.0 is not on the allowlist"],
  );
});

test("keeps the grouping of parentheses, and AND before OR", () => {
  assert.deepEqual(
    problems(allowlist, {
      "(MIT OR GPL-3.0) AND BSD-3-Clause": [pkg("a")],
      "MIT OR GPL-3.0 AND BSD-3-Clause": [pkg("b")],
      "GPL-3.0 AND BSD-3-Clause OR MIT": [pkg("c")],
      "(MIT OR GPL-3.0) AND (Apache-2.0 OR BSD-3-Clause)": [pkg("d")],
    }),
    ["a@1.0.0: (MIT OR GPL-3.0) AND BSD-3-Clause is not on the allowlist"],
  );
});

test("allows a license WITH an exception only when the allowlist has it whole", () => {
  assert.deepEqual(
    problems(
      { allow: ["MIT", "Apache-2.0 WITH LLVM-exception"] },
      {
        "Apache-2.0 WITH LLVM-exception": [pkg("a")],
        "MIT WITH LLVM-exception": [pkg("b")],
        "MIT WITH": [pkg("c")],
      },
    ),
    [
      "b@1.0.0: MIT WITH LLVM-exception is not on the allowlist",
      "c@1.0.0: MIT WITH is not on the allowlist",
    ],
  );
});

test("fails an expression that does not parse", () => {
  assert.deepEqual(
    problems(allowlist, { "(MIT": [pkg("a")], "MIT AND": [pkg("b")], "MIT )": [pkg("c")] }),
    [
      "a@1.0.0: (MIT is not on the allowlist",
      "b@1.0.0: MIT AND is not on the allowlist",
      "c@1.0.0: MIT ) is not on the allowlist",
    ],
  );
});

test("passes an exception only for its name and license; -* names the packages by their start", () => {
  const list = {
    allow: ["MIT"],
    exceptions: [
      { name: "tool", license: "MPL-2.0", reason: "a build tool" },
      { name: "lightningcss-*", license: "MPL-2.0", reason: "the binaries for each platform" },
    ],
  };
  assert.deepEqual(
    problems(list, {
      "MPL-2.0": [
        pkg("tool"),
        pkg("other"),
        pkg("lightningcss-linux-x64-musl"),
        pkg("lightningcss"),
      ],
      "GPL-3.0": [pkg("lightningcss-darwin-arm64")],
    }),
    [
      "other@1.0.0: MPL-2.0 is not on the allowlist",
      "lightningcss@1.0.0: MPL-2.0 is not on the allowlist",
      "lightningcss-darwin-arm64@1.0.0: GPL-3.0 is not on the allowlist",
    ],
  );
});

test("asks a reason for every exception", () => {
  assert.deepEqual(
    problems({ allow: ["MIT"], exceptions: [{ name: "x", license: "MPL-2.0" }] }, {}),
    ['an exception needs a name, a license and a reason: {"name":"x","license":"MPL-2.0"}'],
  );
});

test("reads the crates that are used, and not the ones of this repo", () => {
  const crate = (name, license, source = "registry") => ({
    id: name,
    name,
    version: "1.0.0",
    license,
    source,
  });
  const packages = [
    crate("a", "MIT/Apache-2.0"),
    crate("b", null),
    crate("ours", "MIT", null),
    crate("other-platform", "GPL-3.0"),
  ];
  const nodes = [{ id: "a" }, { id: "b" }, { id: "ours" }];
  const licenses = crateLicenses({ packages, resolve: { nodes } });
  assert.deepEqual(licenses, { "MIT OR Apache-2.0": [pkg("a")], "no license": [pkg("b")] });
  assert.deepEqual(problems(allowlist, licenses), ["b@1.0.0: no license is not on the allowlist"]);
});
