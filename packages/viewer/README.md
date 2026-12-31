# lens3

A small viewer for 3D models on a canvas. The renderer is Rust compiled to WebAssembly, drawn with
WebGL2. It has no buttons of its own and no dependencies, and the code that shows a GLB is less than
150 KB with gzip.

```sh
npm install lens3
```

```js
import { createViewer } from "lens3";

const viewer = await createViewer(document.querySelector("canvas"));
const info = await viewer.load("model.glb");
console.log(info.triangles, viewer.animations);
```

Give the canvas a size with CSS: the viewer follows it. `load` takes a URL, the bytes of a file, or the
files that a user chose or dropped.

## Other formats

It opens GLB, glTF and VRM. For the other formats, give it their importers. Each of them is a worker with
a WebAssembly module of its own, and nothing of it is fetched before the first file that needs it:

```js
import fbx from "lens3/importers/fbx";
import mesh from "lens3/importers/mesh"; // OBJ, STL and PLY

const viewer = await createViewer(canvas, { importers: [mesh, fbx] });
```

`lens3/importers/all` is the list of all of them: `3ds`, `3mf`, `abc`, `amf`, `bvh`, `dae`, `fbx`,
`mesh`, `mmd` (PMX and PMD), `off`, `points` (PCD and XYZ), `splat` (SPLAT, SPZ, and PLY with splats),
`usd`, `vox` and `x3d` (VRML and X3D).

**The CAD formats are not in this package**, such as STEP, IGES and the files of SolidWorks and Fusion:
they would add about 300 MB. The [repository](https://github.com/kmk2t/lens3) has them.

## Edit a model

`lens3/edit` moves, paints and deletes parts of the model that a viewer shows, and saves it as a GLB.

## Bundlers

The package is made of ES modules that find their workers and `.wasm` files with
`new URL("…", import.meta.url)`. Vite 8 needs no settings for that, neither for `vite dev` nor for
`vite build`.

## More

The [README of the repository](https://github.com/kmk2t/lens3#use-the-viewer-in-a-page) shows how to
open dropped files and folders, what goes wrong and with which code, how to edit, and what of each
format is not shown.

## License

[MIT](https://github.com/kmk2t/lens3/blob/main/LICENSE). The licenses of the code of others are in
`THIRD_PARTY_NOTICES`.
