# Formats

miru3d opens 25 kinds of files. glTF opens right away, and each of the others has an importer, which is loaded with the first file that needs it.

[![](../examples/formats/preview.webp) Run the example: One model in 20 formats](../examples/formats/)

## Importers

It opens glTF. For the other formats, give it their importers. Each of them is a worker with a
WebAssembly module of its own, and nothing of it is fetched before the first file that needs it:

```js
import fbx from "miru3d/importers/fbx";
import mesh from "miru3d/importers/mesh"; // OBJ, STL and PLY

const viewer = await createViewer(canvas, { importers: [mesh, fbx] });
```

`miru3d/importers/all` is the list of all of them. The others are `3ds`, `3mf`, `abc`, `amf`, `bvh`,
`dae`, `mmd` (PMX and PMD), `off`, `points` (PCD and XYZ), `splat` (SPLAT, SPZ, and PLY with splats),
`usd`, `vox` and `x3d` (VRML and X3D). A page that mostly shows glTF can leave the list out of its
first load: `importers: () => import("miru3d/importers/all").then((m) => m.default)` is called when
the first model needs an importer.

## Which importer opens what

What is shown of each format, and what is not, is in the [README](../../README.md#what-it-opens).

### Scenes and characters

| Format  | Files                    | Import                 |
| ------- | ------------------------ | ---------------------- |
| GLB     | `.glb`                   | built in               |
| glTF    | `.gltf`                  | built in               |
| VRM     | `.vrm`                   | built in               |
| FBX     | `.fbx`                   | `miru3d/importers/fbx` |
| USD     | `.usd`, `.usda`, `.usdc` | `miru3d/importers/usd` |
| USDZ    | `.usdz`                  | `miru3d/importers/usd` |
| DAE     | `.dae`                   | `miru3d/importers/dae` |
| Alembic | `.abc`                   | `miru3d/importers/abc` |

### Shapes and 3D printing

| Format | Files                              | Import                  |
| ------ | ---------------------------------- | ----------------------- |
| OBJ    | `.obj`, with its `.mtl`            | `miru3d/importers/mesh` |
| STL    | `.stl`                             | `miru3d/importers/mesh` |
| PLY    | `.ply`                             | `miru3d/importers/mesh` |
| 3MF    | `.3mf`                             | `miru3d/importers/3mf`  |
| 3DS    | `.3ds`                             | `miru3d/importers/3ds`  |
| OFF    | `.off`                             | `miru3d/importers/off`  |
| AMF    | `.amf`                             | `miru3d/importers/amf`  |
| VRML   | `.wrl`, `.wrz`, `.vrml`            | `miru3d/importers/x3d`  |
| X3D    | `.x3d`, `.x3dv`, `.x3dz`, `.x3dvz` | `miru3d/importers/x3d`  |

### Splats, points, voxels and motion

| Format | Files                            | Import                    |
| ------ | -------------------------------- | ------------------------- |
| SPLAT  | `.splat`, and `.ply` with splats | `miru3d/importers/splat`  |
| SPZ    | `.spz`                           | `miru3d/importers/splat`  |
| PCD    | `.pcd`                           | `miru3d/importers/points` |
| XYZ    | `.xyz`                           | `miru3d/importers/points` |
| VOX    | `.vox`                           | `miru3d/importers/vox`    |
| BVH    | `.bvh`                           | `miru3d/importers/bvh`    |
| PMX    | `.pmx`                           | `miru3d/importers/mmd`    |
| PMD    | `.pmd`                           | `miru3d/importers/mmd`    |

## Gaussian splats

Splats bring their own light: lights, shadows, the environment and tone mapping do not change them. [See them run](../examples/splats/).
