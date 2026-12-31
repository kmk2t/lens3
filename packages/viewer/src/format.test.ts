import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "vitest";
import { detect, MODEL } from "./format.ts";

const kind = (name: string, start = "") => detect(name, new TextEncoder().encode(start));
const step = (schema: string) =>
  `ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_SCHEMA(('${schema}'));\nENDSEC;`;

test("goes by the content before the name", () => {
  expect(kind("a.obj", "glTF\u0002")).toBe("gltf");
  expect(kind("model", '\n{ "asset": {} }')).toBe("gltf");
  expect(kind("a.glb", "BLENDER-v405")).toBe("blend");
  expect(kind("a.txt", "//Maya ASCII 2025 scene")).toBe("maya");
  expect(kind("a.obj", "; FBX 7.4.0 project file\n")).toBe("fbx");
  expect(kind("a.obj", "ply\nformat ascii 1.0\n")).toBe("ply");
  expect(kind("a.obj", "solid x\n  facet normal 0 0 1\n")).toBe("stl");
  expect(kind("a.obj", "solid x\nendsolid x\n")).toBe("stl");
});

test("knows the files of the tests without their names", () => {
  for (const [name, format] of [
    ["tube.glb", "gltf"],
    ["tube.fbx", "fbx"],
    ["tube.ply", "ply"],
    ["tube.stl", "stl"],
    ["tube.usda", "usd"],
    ["tube.usdc", "usd"],
    ["tube.usdz", "usd"],
    ["tube.dae", "dae"],
    ["tube.3mf", "3mf"],
    ["tube.bvh", "bvh"],
    ["house.vox", "vox"],
    ["tube.3ds", "3ds"],
    ["tube.pmx", "pmx"],
    ["tube.pmd", "pmd"],
    ["tube.pcd", "pcd"],
    ["splats.ply", "splat"],
    ["splats-packed.ply", "splat"],
    ["splats-4.spz", "spz"],
    ["splats.glb", "gltf"],
    ["tube.off", "off"],
    ["tube.amf", "amf"],
    ["tube.x3d", "x3d"],
    ["tube.abc", "abc"],
  ] as const) {
    const bytes = readFileSync(join(import.meta.dirname, "../../../fixtures", name));
    expect(detect("", bytes), name).toBe(format);
  }
});

test("goes by the name when the content does not tell", () => {
  expect(kind("a.OBJ", "v 0 0 0")).toBe("obj");
  expect(kind("a.stl", "cut off")).toBe("stl");
  expect(kind("a.stl", `OFF-road wheel${" ".repeat(66)}\x01\0\0\0${"\0".repeat(50)}`)).toBe("stl");
  expect(kind("a.blend1", "packed")).toBe("blend");
  expect(kind("a.fbx")).toBe("fbx");
  expect(kind("a.blend", "\u0028compressed")).toBe("blend");
  expect(kind("a.xyz", "1 2 3")).toBe("xyz");
  expect(kind("a.xml", '<?xml version="1.0"?>\n<amf unit="inch">')).toBe("amf");
  expect(kind("a.txt", "#VRML V2.0 utf8\n")).toBe("vrml");
  // Packed with gzip, only the name tells.
  expect(kind("a.wrl", "\u001f\u008b")).toBe("vrml");
  expect(kind("a.wrl", "#X3D V3.3 utf8\n")).toBe("x3d");
  expect(kind("a.off", "OFF490 518 0")).toBe("off");
  expect(kind("a.max")).toBe("max");
  expect(kind("a.c4d")).toBe("c4d");
  expect(kind("a.mb")).toBe("maya");
  expect(kind("a.3mf", "PK\u0003\u0004")).toBe("3mf");
  expect(kind("a.usdz")).toBe("usd");
  expect(kind("a.3DS", "MM\u0000*")).toBe("3ds");
  expect(kind("a.tif", "MM\u0000*")).toBeUndefined();
  expect(kind("a.zip", "PK\u0003\u0004")).toBeUndefined();
  expect(kind("a.svg", "<svg>")).toBeUndefined();
  expect(kind("a.txt", "solid ground")).toBeUndefined();
  expect(kind("obj")).toBeUndefined();
});

test("tells splats from other files", () => {
  const ply = (...names: string[]) =>
    kind(
      "a.ply",
      `ply\r\nformat ascii 1.0\r\nelement vertex 1\r\n${names.map((n) => `property float ${n}\r\n`).join("")}end_header\r\n`,
    );
  expect(ply("x", "y", "z", "red")).toBe("ply");
  expect(ply("x", "y", "z", "f_dc_0", "opacity")).toBe("ply");
  expect(ply("x", "y", "z", "f_dc_0", "opacity", "scale_0", "rot_0")).toBe("splat");
  // A SPLAT is only numbers, which can look like anything.
  expect(kind("a.splat", `{${" ".repeat(31)}`)).toBe("splat");
  expect(kind("a.splat", "glTF")).toBe("gltf");
  expect(kind("a.spz", "\u001f\u008b")).toBe("spz");
  expect(kind("a.obj", "NGSP")).toBe("spz");
});

test("tells IFC from STEP", () => {
  expect(kind("a.step", step("IFC4"))).toBe("ifc");
  expect(kind("a.step", step("AUTOMOTIVE_DESIGN"))).toBe("step");
});

test("tells the CAD programs apart that use the same names", () => {
  expect(kind("a.prt", "#UGC:2 PART 1234")).toBe("creo");
  expect(kind("a.prt.12", "#UGC:2 PART 1234")).toBe("creo");
  expect(kind("a.asm", "#UGC:2 ASSEMBLY 1234")).toBe("creo");
  expect(kind("a.prt", "SPLMSSTR")).toBe("nx");
  expect(kind("a.prt")).toBe("nx");
  expect(kind("a.asm")).toBe("solidedge");
  expect(kind("a.bin", "V5_CFV2")).toBe("catia");
  expect(kind("a.txt", "\nCASCADE Topology V1, (c) Matra-Datavision\n")).toBe("freecad");
  expect(kind("a.txt", "Open CASCADE Topology V4 (c)\n")).toBe("freecad");
  expect(kind("a", `${" ".repeat(72)}S      1\n`)).toBe("iges");
  expect(kind("a", `${" ".repeat(72)}S0000001\r\n`)).toBe("iges");
});

test("finds the models among other files", () => {
  for (const name of ["a.STEP", "a.stp", "a.igs", "a.brep", "a.brp", "a.prt.3", "a.CATPart"])
    expect(MODEL.test(name), name).toBe(true);
  for (const name of ["a.max", "a.png", "a.step.3", "a.3"]) expect(MODEL.test(name)).toBe(false);
});
