import type { Importer } from "../convert.ts";
import _3dm from "./3dm.ts";
import _3ds from "./3ds.ts";
import _3mf from "./3mf.ts";
import abc from "./abc.ts";
import amf from "./amf.ts";
import bvh from "./bvh.ts";
import catia from "./catia.ts";
import creo from "./creo.ts";
import dae from "./dae.ts";
import fbx from "./fbx.ts";
import freecad from "./freecad.ts";
import fusion from "./fusion.ts";
import iges from "./iges.ts";
import inventor from "./inventor.ts";
import mesh from "./mesh.ts";
import mmd from "./mmd.ts";
import nx from "./nx.ts";
import off from "./off.ts";
import points from "./points.ts";
import solidedge from "./solidedge.ts";
import solidworks from "./solidworks.ts";
import splat from "./splat.ts";
import step from "./step.ts";
import usd from "./usd.ts";
import vox from "./vox.ts";
import x3d from "./x3d.ts";

const all: readonly Importer[] = [
  _3dm,
  _3ds,
  _3mf,
  abc,
  amf,
  bvh,
  catia,
  creo,
  dae,
  fbx,
  freecad,
  fusion,
  iges,
  inventor,
  mesh,
  mmd,
  nx,
  off,
  points,
  solidedge,
  solidworks,
  splat,
  step,
  usd,
  vox,
  x3d,
];
export default all;
