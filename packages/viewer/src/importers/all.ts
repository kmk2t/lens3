import cad from "../cad.ts";
import type { Importer } from "../convert.ts";
import _3ds from "./3ds.ts";
import _3mf from "./3mf.ts";
import abc from "./abc.ts";
import amf from "./amf.ts";
import bvh from "./bvh.ts";
import dae from "./dae.ts";
import fbx from "./fbx.ts";
import mesh from "./mesh.ts";
import mmd from "./mmd.ts";
import off from "./off.ts";
import points from "./points.ts";
import splat from "./splat.ts";
import usd from "./usd.ts";
import vox from "./vox.ts";
import x3d from "./x3d.ts";

const all: readonly Importer[] = [
  _3ds,
  _3mf,
  abc,
  amf,
  bvh,
  dae,
  fbx,
  mesh,
  mmd,
  off,
  points,
  splat,
  usd,
  vox,
  x3d,
  ...cad,
];
export default all;
