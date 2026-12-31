# lens3

A small viewer for 3D models on a canvas. The renderer is Rust compiled to WebAssembly, drawn with
WebGL2. It has no buttons of its own and no dependencies, and the code that shows a GLB is less than
160 KB with gzip.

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

## Light and shadows

The page decides about the light and the shadows. Without a word about them, a model has a white sky,
a warm ground, one sun, and no shadows:

```js
const viewer = await createViewer(canvas, {
  lights: {
    sky: { color: 0xffffff, intensity: 1 },
    ground: { color: 0xd8cfc0, intensity: 0.5 },
    suns: [
      { color: 0xfff6ea, intensity: 1.7, from: [-1, 6.6, 1.7] }, // throws the shadows
      { intensity: 0.9, from: [-2.5, 2.6, 5] },
    ],
  },
  shadows: { blur: 0.02, floor: { y: 0, opacity: 0.13 } },
});
// Not every GPU can draw them. The model is shown all the same.
if (!viewer.castsShadows) canvas.classList.add("flat");
// Later as well. What is left out gets its default; without an argument, the shadows go away.
viewer.setLights({ sky: { intensity: 0.4 } });
viewer.setShadows();
```

The numbers are those of three.js: `sky` and `ground` are the two colors of its `HemisphereLight`, each
with an intensity of its own, and a sun is a `DirectionalLight` with its `position` as `from`. There can
be four suns, and the first one throws the shadows. They fall on the model itself, and on a floor that
shows nothing else (`floor: false` leaves it out). `strength` is how much of the sun they take away,
`blur` how wide their soft edge is, as a share of the size of the model. What is more than half
see-through, points, lines and Gaussian splats throw no shadow, and none falls on splats. Shadows are
drawn anew only when something but the camera moves. A clear coat (`KHR_materials_clearcoat`) is
not drawn.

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
