import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

function sections(changelog) {
  return new Map(
    changelog
      .split(/^## /m)
      .slice(1)
      .map((section) => {
        const [heading, ...lines] = section.split("\n");
        return [/^\[?([^\]\s]+)/.exec(heading)?.[1], lines.join("\n").trim()];
      }),
  );
}

export function sectionOrUnreleased(changelog, version) {
  const all = sections(changelog);
  return all.get(version) ?? all.get("Unreleased") ?? "";
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const version = process.argv[2];
  if (!version) {
    console.error("Which version? node scripts/changelog-section.mjs 1.2.3");
    process.exit(2);
  }
  const changelog = readFileSync(join(import.meta.dirname, "../CHANGELOG.md"), "utf8");
  console.log(
    sectionOrUnreleased(changelog, version) || "CHANGELOG.md has no notes for this version.",
  );
}
