// The CAD formats in `lens3/importers/all`. Their WASM is about 50 times as large as all the rest, so
// the package for npm has no files for them, and an empty list here: see scripts/build-package.mjs.
import type { Importer } from "./convert.ts";
import _3dm from "./importers/3dm.ts";
import catia from "./importers/catia.ts";
import creo from "./importers/creo.ts";
import freecad from "./importers/freecad.ts";
import fusion from "./importers/fusion.ts";
import iges from "./importers/iges.ts";
import inventor from "./importers/inventor.ts";
import nx from "./importers/nx.ts";
import solidedge from "./importers/solidedge.ts";
import solidworks from "./importers/solidworks.ts";
import step from "./importers/step.ts";

const cad: readonly Importer[] = [
  _3dm,
  catia,
  creo,
  freecad,
  fusion,
  iges,
  inventor,
  nx,
  solidedge,
  solidworks,
  step,
];
export default cad;
