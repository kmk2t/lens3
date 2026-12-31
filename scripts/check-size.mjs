// Checks how much a visitor loads:  node scripts/check-size.mjs
// Before the first model, that is the page's own script and the core. The parts for KTX2, Draco and
// other formats are loaded only for the models that need them. The importers have limits of their
// own, each with the script of its worker.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { gzipSync } from "node:zlib";

const dist = join(import.meta.dirname, "../packages/app/dist");
const html = readFileSync(join(dist, "index.html"), "utf8");
const groups = {
  "the first load": { limit: 160_000, has: (n) => /^lens3_web_bg/.test(n) || html.includes(n) },
  // Only a script: the core has what it needs.
  editing: { limit: 25_000, wasm: 0, has: (n) => /^edit\b/.test(n) },
  "OBJ, STL, PLY": { limit: 120_000, has: (n) => /^mesh\b|^lens3_import_mesh_/.test(n) },
  FBX: { limit: 200_000, has: (n) => /^fbx\b|^lens3_import_fbx_/.test(n) },
  USD: { limit: 750_000, has: (n) => /^usd\b|^lens3_import_usd_/.test(n) },
  DAE: { limit: 550_000, has: (n) => /^dae\b|^lens3_import_dae_/.test(n) },
  "3MF": { limit: 500_000, has: (n) => /^3mf\b|^lens3_import_3mf_/.test(n) },
  BVH: { limit: 75_000, has: (n) => /^bvh\b|^lens3_import_bvh_/.test(n) },
  VOX: { limit: 75_000, has: (n) => /^vox\b|^lens3_import_vox_/.test(n) },
  "3DS": { limit: 75_000, has: (n) => /^3ds\b|^lens3_import_3ds_/.test(n) },
  MMD: { limit: 75_000, has: (n) => /^mmd\b|^lens3_import_mmd_/.test(n) },
  points: { limit: 75_000, has: (n) => /^points\b|^lens3_import_points_/.test(n) },
  splats: { limit: 120_000, has: (n) => /^splat\b|^splats\b|^lens3_import_splat_/.test(n) },
  OFF: { limit: 75_000, has: (n) => /^off\b|^lens3_import_off_/.test(n) },
  AMF: { limit: 110_000, has: (n) => /^amf\b|^lens3_import_amf_/.test(n) },
  X3D: { limit: 170_000, has: (n) => /^x3d\b|^lens3_import_x3d_/.test(n) },
  Alembic: { limit: 75_000, has: (n) => /^abc\b|^lens3_import_abc_/.test(n) },
};
// Most of a CAD importer is what all of them share: the surfaces and how they are cut.
const cad = {
  step: 7_000_000,
  iges: 7_000_000,
  "3dm": 7_500_000,
  freecad: 7_500_000,
  solidworks: 11_500_000,
  fusion: 16_000_000,
  inventor: 8_500_000,
  catia: 9_500_000,
  nx: 8_000_000,
  solidedge: 7_500_000,
  creo: 8_000_000,
};
for (const [name, limit] of Object.entries(cad)) {
  const own = new RegExp(`^${name}\\b|^lens3_import_${name}_`);
  groups[name] = { limit, has: (n) => own.test(n) };
}
const files = readdirSync(join(dist, "assets"))
  .filter((n) => /\.(js|wasm)$/.test(n))
  .map((name) => {
    const size = gzipSync(readFileSync(join(dist, "assets", name)), { level: 9 }).length;
    const group = Object.keys(groups).find((g) => groups[g].has(name));
    return { name, size, group };
  });
const kb = (n) => (n / 1000).toFixed(1);
for (const { name, size, group = "on demand" } of files)
  console.log(`${kb(size).padStart(6)} KB  ${group.padEnd(14)}  ${name}`);
for (const [group, { limit, wasm = 1 }] of Object.entries(groups)) {
  const own = files.filter((f) => f.group === group);
  const total = own.reduce((sum, f) => sum + f.size, 0);
  const found = own.length > 0 && own.filter((f) => f.name.endsWith(".wasm")).length === wasm;
  const ok = found && total <= limit;
  console.log(`${ok ? "OK" : "NG"} ${group}: ${kb(total)} KB of ${limit / 1000} KB (gzip)`);
  if (!ok) process.exitCode = 1;
}
