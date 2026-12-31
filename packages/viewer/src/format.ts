/** Formats that an importer turns into glTF */
export type Importable = Mesh | Cad;
type Mesh =
  | "obj"
  | "stl"
  | "ply"
  | "fbx"
  | "usd"
  | "dae"
  | "3mf"
  | "bvh"
  | "vox"
  | "3ds"
  | "pmx"
  | "pmd"
  | "pcd"
  | "xyz"
  /** SPLAT and PLY */
  | "splat"
  | "spz"
  | "off"
  | "amf"
  | "vrml"
  | "x3d"
  | "abc";
type Cad =
  | "step"
  | "iges"
  | "3dm"
  | "freecad"
  | "solidworks"
  | "fusion"
  | "inventor"
  | "catia"
  | "nx"
  | "solidedge"
  | "creo";
/** Formats that are known, and that lens3 will not open */
export type Closed = "max" | "maya" | "c4d" | "ifc" | "blend" | "skp";
export type Format = "gltf" | Importable | Closed;

const NAMES: Record<string, Format> = {
  ...{ glb: "gltf", gltf: "gltf", vrm: "gltf" },
  ...{ obj: "obj", stl: "stl", ply: "ply", fbx: "fbx" },
  ...{ usd: "usd", usda: "usd", usdc: "usd", usdz: "usd" },
  ...{ dae: "dae", "3mf": "3mf", bvh: "bvh" },
  ...{ vox: "vox" },
  ...{ "3ds": "3ds" },
  ...{ pmx: "pmx", pmd: "pmd" },
  ...{ pcd: "pcd", xyz: "xyz" },
  ...{ splat: "splat", spz: "spz" },
  ...{ off: "off" },
  ...{ amf: "amf" },
  ...{ wrl: "vrml", wrz: "vrml", vrml: "vrml", x3d: "x3d", x3dv: "x3d", x3dz: "x3d", x3dvz: "x3d" },
  ...{ abc: "abc" },
  ...{ step: "step", stp: "step", iges: "iges", igs: "iges", "3dm": "3dm" },
  ...{ fcstd: "freecad", brep: "freecad", brp: "freecad" },
  ...{ sldprt: "solidworks", sldasm: "solidworks", f3d: "fusion", f3z: "fusion" },
  ...{ ipt: "inventor", iam: "inventor", catpart: "catia", catproduct: "catia" },
  // Creo uses the last two as well, and tells so in its first bytes.
  ...{ par: "solidedge", psm: "solidedge", asm: "solidedge", prt: "nx" },
  ...{ max: "max", ma: "maya", mb: "maya", c4d: "c4d", ifc: "ifc", blend: "blend", skp: "skp" },
};
/** The names of files that are models, for finding the one to open among many */
export const MODEL =
  /\.(glb|gltf|vrm|obj|stl|ply|fbx|usd[acz]?|dae|3mf|bvh|abc|wrl|wrz|vrml|x3d|x3dv|x3dz|x3dvz|amf|off|pcd|xyz|splat|spz|pmx|pmd|3ds|vox|ste?p|ige?s|3dm|fcstd|bre?p|sld(?:prt|asm)|f3[dz]|ipt|iam|catpart|catproduct|par|psm|(?:prt|asm)(?:\.\d+)?)$/i;
export const KNOWN =
  /\.(glb|gltf|vrm|obj|stl|ply|fbx|usd[acz]?|dae|3mf|bvh|abc|wrl|wrz|vrml|x3d|x3dv|x3dz|x3dvz|amf|off|pcd|xyz|splat|spz|pmx|pmd|3ds|vox|ste?p|ige?s|3dm|fcstd|bre?p|sld(?:prt|asm)|f3[dz]|ipt|iam|catpart|catproduct|par|psm|(?:prt|asm)(?:\.\d+)?|max|ma|mb|c4d|ifc|blend|skp)$/i;

/** What a file is: by its first bytes, and by its name only when they do not tell. */
export function detect(name: string, bytes: Uint8Array): Format | undefined {
  const start = new TextDecoder("latin1").decode(bytes.subarray(0, 4096));
  if (start.startsWith("glTF")) return "gltf";
  if (start.startsWith("NGSP")) return "spz";
  // It is nothing but numbers, and those can look like the start of another format.
  if (/\.splat$/i.test(name) && !start.startsWith("ply") && bytes.length % 32 === 0) return "splat";
  // Its first 80 bytes can be any text, also one that looks like another format.
  if (isBinaryStl(bytes)) return "stl";
  if (start.startsWith("Kaydara FBX Binary") || /^; FBX |^\s*FBXHeaderExtension:/m.test(start))
    return "fbx";
  if (/^ply\r?\n?/.test(start) && /^format /m.test(start))
    return hasSplats(bytes) ? "splat" : "ply";
  if (start.startsWith("PXR-USDC") || start.startsWith("#usda ")) return "usd";
  if (start.startsWith("VOX ")) return "vox";
  if (start.startsWith("Ogawa")) return "abc";
  if (is3ds(bytes)) return "3ds";
  if (/^(# \.PCD|VERSION [\d.]+\s+FIELDS |FIELDS )/.test(start)) return "pcd";
  if (/^\s*(ST)?C?N?4?n?OFF\b/.test(start)) return "off";
  if (/^PMX /i.test(start)) return "pmx";
  if (start.startsWith("Pmd")) return "pmd";
  if (/^(ï»¿)?\s*HIERARCHY\s/.test(start)) return "bvh";
  if (/^(ï»¿)?\s*</.test(start) && /<COLLADA\s/.test(start)) return "dae";
  if (/^(ï»¿)?\s*</.test(start) && /<amf[\s>]/.test(start)) return "amf";
  if (/^(ï»¿)?\s*</.test(start) && /<X3D[\s>]/.test(start)) return "x3d";
  if (/^(ï»¿)?#(VRML|X3D) V/.test(start)) return start.includes("#VRML") ? "vrml" : "x3d";
  if (start.startsWith("PK\u0003\u0004")) {
    const first = firstOfZip(start);
    // The first file in a USDZ is the model, and nothing is compressed.
    if (/\.usd[ac]?$/i.test(first)) return "usd";
    if (/\.amf$/i.test(first)) return "amf";
    if (/\.x3dv?$/i.test(first)) return "x3d";
    if (/3D\/[^\0]*\.model/i.test(start)) return "3mf";
    if (start.startsWith("Document.xml", 30)) return "freecad";
  }
  if (start.startsWith("BLENDER")) return "blend";
  if (start.startsWith("//Maya ASCII") || /^FOR[48].{4,12}Maya/s.test(start)) return "maya";
  if (start.startsWith("QC4DC4D6") || start.startsWith("MC4DC4D6")) return "c4d";
  // An IFC is written like a STEP file, and tells in its head what it is.
  if (start.startsWith("ISO-10303-21"))
    return /FILE_SCHEMA\s*\(\s*\(\s*'IFC/i.test(start) ? "ifc" : "step";
  if (start.startsWith("3D Geometry File Format")) return "3dm";
  // Every line of an IGES has 80 columns, and those of its head end in S and a number.
  if (/^[^\r\n]{72}S {0,6}0*1\s/.test(start)) return "iges";
  if (/^\s*(DBRep_DrawableShape\s+)?(Open )?CASCADE Topology V/.test(start)) return "freecad";
  if (start.startsWith("V5_CFV2")) return "catia";
  if (start.startsWith("#UGC:")) return "creo";
  if (start.startsWith("SPLMSSTR")) return "nx";
  if (/^(ï»¿)?\s*\{/.test(start)) return "gltf";
  if (/^\s*solid\b/i.test(start) && /^\s*(facet|endsolid)\b/im.test(start)) return "stl";
  // Creo counts its versions behind the name, and Blender its older copies.
  const end = /\.([^.]+)(\.\d+)?$/.exec(name)?.[1]?.toLowerCase() ?? "";
  return NAMES[end.replace(/^blend\d+$/, "blend")];
}

/** Whether a PLY has all that splats need. Others with only their colors are shown as points. */
function hasSplats(bytes: Uint8Array): boolean {
  const start = new TextDecoder("latin1").decode(bytes.subarray(0, 1 << 16));
  const names = new Set<string | undefined>();
  for (const line of (start.split("end_header")[0] ?? "").split(/[\r\n]+/))
    if (/^\s*property\s/.test(line)) names.add(line.trim().split(/\s+/).at(-1));
  return (
    names.has("packed_position") ||
    ["f_dc_0", "scale_0", "rot_0", "opacity"].every((name) => names.has(name))
  );
}

/** The name of the first file in a zip */
function firstOfZip(start: string): string {
  const length = start.charCodeAt(26) + start.charCodeAt(27) * 256;
  return start.slice(30, 30 + length);
}

/** Its first chunk has a number and the length of the file, and in it are chunks again. */
function is3ds(b: Uint8Array): boolean {
  if (b.length < 16 || b[0] !== 0x4d || b[1] !== 0x4d) return false;
  const view = new DataView(b.buffer, b.byteOffset);
  return view.getUint32(2, true) <= b.length && [2, 0x3d3d].includes(view.getUint16(6, true));
}

/** It has no name in it, but its length has to fit the number of its triangles. */
function isBinaryStl(bytes: Uint8Array): boolean {
  if (bytes.length < 134) return false;
  const count = new DataView(bytes.buffer, bytes.byteOffset).getUint32(80, true);
  return bytes.length === 84 + count * 50;
}
