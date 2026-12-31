# lens3

A small viewer for 3D models, for the Mac and the browser. Open a file, look at it from all sides,
and check its size, triangles, bones, animations and textures before you put it into a game.

[日本語](README.ja.md)

- **Fast to open.** The renderer is Rust compiled to WebAssembly, drawn with WebGL2.
- **Small.** The Mac app uses the web view of macOS; it does not carry a browser. The code that
  shows a GLB is less than 170 KB with gzip.
- **Private.** The files are never uploaded. The page opens them itself and talks to no server.
- **More loads on demand.** Draco, KTX2, FBX, USD, DAE, 3MF, BVH, VOX, 3DS, MMD, PCD with XYZ, OFF,
  AMF, VRML with X3D, Alembic, Gaussian splats, every CAD format and the group of OBJ, STL and PLY
  have parts of their own. They are fetched only when you open such a file.

## What it opens

| Format         | What is shown                                                                                                            | Unit and axes                                   |
| -------------- | ------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------- |
| GLB, glTF, VRM | See below. A VRM is shown as the glTF inside it                                                                          | Meters                                          |
| FBX            | Skins, morph targets, animations, colors and images, also packed                                                         | In meters with Y up, whatever the file uses     |
| USD, USDZ      | Skins, morph targets, animations, materials, images, references                                                          | In meters with Y up, whatever the file uses     |
| DAE            | Skins, morph targets, animations, colors and images                                                                      | In meters with Y up, whatever the file uses     |
| 3MF            | Parts put together, with their colors and images                                                                         | In meters, turned from Z up to Y up             |
| CAD            | See the next table                                                                                                       | In meters, turned from Z up to Y up             |
| BVH            | The bones as lines, and how they move                                                                                    | No unit. Y up                                   |
| VOX            | The scene of MagicaVoxel: models put together, metal, glass, light                                                       | No unit: a voxel is 1. Turned from Z up to Y up |
| 3DS            | Shapes with colors, images and smooth groups                                                                             | No unit. Turned from Z up to Y up               |
| PMX, PMD (MMD) | The body with its colors, images and bones                                                                               | No unit. Y up, and looking to the front         |
| BLEND          | Only in the Mac app, and only with Blender installed                                                                     | In meters, turned from Z up to Y up             |
| PCD, XYZ       | Points with their colors, and shading if the file has normals                                                            | No unit. Turned from Z up to Y up               |
| Gaussian splat | PLY, SPLAT and SPZ, with colors that change with the direction. A GLB can have them too                                  | No unit. PLY and SPLAT are turned to Y up       |
| OFF            | Faces or points, with their colors                                                                                       | No unit. Shown as the numbers are, with Y up    |
| AMF            | Objects put together, with their colors. Also packed                                                                     | In meters, turned from Z up to Y up             |
| VRML, X3D      | Every way to write them, also packed: shapes, images, bodies with a skin, and what a clock turns, moves or resizes. Y up | In meters. VRML is version 2.0 (97)             |
| Alembic        | The shapes as they are at the start, with colors of vertices                                                             | The numbers as they are, Y up                   |
| OBJ            | With its MTL and images                                                                                                  | No unit, so the size has none. Y up             |
| STL            | Text and binary                                                                                                          | No unit. Z up, as most programs write it        |
| PLY            | Faces or points, text and binary, colors of vertices, one image                                                          | No unit. Shown as the numbers are, with Y up    |

Images can be PNG, JPEG, WebP, KTX2, AVIF, GIF, BMP or TGA. DDS and PSD are not read.

Only Blender can read all of a BLEND file. So the Mac app starts the Blender of this Mac in the
background, has it export the scene as a GLB, and shows that. Scripts inside the file do not run, and
neither the file nor the settings of Blender are changed. As always in Blender, the file can use
images and parts from anywhere on this Mac. The panel names the ones from outside of its folder,
since a save has them too. In a browser, or without Blender, lens3 says how to export the file.

Before it starts Blender, the app checks that the Blender Foundation signed it. For any other one,
such as a Blender that you built yourself, it shows where that is and asks, once until the app ends.
There is no limit for the time, as a large scene can take long: "Cancel" ends Blender.

CAD files hold exact surfaces, which lens3 cuts into triangles: finely for a small model, coarser for
one with thousands of faces. Assemblies are put together, with the colors of bodies and faces.

| Program             | Files                     | Tried with                                                     |
| ------------------- | ------------------------- | -------------------------------------------------------------- |
| Any (STEP)          | `.step`, `.stp`           | An assembly with colors                                        |
| Any (IGES)          | `.iges`, `.igs`           | A part of three solids with colors                             |
| Rhino               | `.3dm`                    | A part of three solids with colors, not written by Rhino       |
| FreeCAD             | `.FCStd`                  | An assembly with colors, not written by FreeCAD                |
| Open CASCADE (BREP) | `.brep`, `.brp`           | One solid. There are no colors in the file                     |
| SolidWorks          | `.sldprt`, `.sldasm`      | A part of three solids with colors, not written by SolidWorks  |
| Fusion              | `.f3d`, `.f3z`            | A part of three solids with colors, not written by Fusion      |
| NX                  | `.prt`                    | A part of three solids with colors, not written by NX          |
| Solid Edge          | `.par`, `.psm`, `.asm`    | The same, not written by Solid Edge. Colors are not shown      |
| Inventor            | `.ipt`, `.iam`            | No real file yet, only damaged ones. It may not work           |
| CATIA V5            | `.CATPart`, `.CATProduct` | No real file yet, only damaged ones. It may not work           |
| Creo                | `.prt`, `.asm`            | No real file yet, only damaged ones. Surfaces may be missing   |
| SketchUp            | `.skp`                    | Does not open: cadmpeg reads no shapes from it. Use GLB or DAE |

Not shown:

- **VRM:** its toon look, expressions and physics.
- **FBX:** lights, curves and curved surfaces, constraints, cache files, simpler shapes for a
  distance (LODs), steps between morph targets, a second skin on a mesh, layers of textures, and
  images for bumps, metalness, roughness, occlusion and opacity. A vertex follows its four strongest
  bones.
- **USD** (also USDA, USDC and USDZ)**:** lights, curves and curved surfaces, meshes whose points are
  stored for every frame, steps between morph targets, and separate images for metalness and
  roughness. Surfaces made for subdivision keep their coarse shape and only get smooth shading. A
  vertex follows its four strongest bones.
- **DAE:** lights, curves and curved surfaces, constraints, physics and polygons with holes. A vertex
  follows its four strongest bones.
- **3MF:** mixes of several materials. A file that needs an extension for slices or lattices does
  not open.
- **CAD:** sketches, dimensions, curves on their own, hidden parts, images on the surface, the
  colors of Solid Edge, and the history of how a part was made. When surfaces cannot be read, the
  panel says how many. The formats of SolidWorks, Fusion, NX, Solid Edge, Inventor, CATIA and Creo
  are not public, so parts of a file can be missing: a STEP file from the same program is the safer
  choice. An assembly needs the files of its parts next to it.
- **BVH:** there is no body in the file, only bones.
- **VOX:** animations (the first step is shown), hidden models and layers, clouds, and materials of
  files from before 2018. Light parts are bright, but light up nothing around them.
- **3DS:** animations, lights, cameras, further places of the same shape, and images for bumps,
  opacity and a second layer.
- **PMX, PMD:** motion (VMD files), faces, physics, outlines, and the images for shades and
  reflections. An image is either there or not at each point, never half transparent.
- **BLEND:** what Blender does not put into a GLB: lights, hidden objects, hair, volumes, and
  materials made of more than images and plain values. Also what geometry nodes place, when that is
  more than 10 million faces. Of the modifiers, only an armature is applied
  to a mesh with shape keys. Drivers that need a script stand still.
- **PCD, XYZ:** how strong the light came back, and all other measured numbers. A model that is far
  from its origin, such as a survey, is moved there. An XYZ does not say what its numbers are, so
  lens3 tells colors and normals from their size.
- **OFF:** the binary kind does not open, and neither do shapes with more than 3 dimensions.
- **AMF:** images, colors made by a formula, mixes of materials, and curved triangles, which stay
  flat.
- **VRML and X3D:** VRML 1.0, nodes that the file makes up itself (`PROTO`), files in the file
  (`Inline`), text, flat shapes, NURBS, images written as numbers (`PixelTexture`), other animations
  than turning, moving and resizing, scripts, lights and views.
- **Alembic:** all movement, curves that are not straight from point to point, and files of the old
  kind (HDF5). Alembic has no materials and images, so most models are gray.
- **OBJ:** lines, single points and curves, and images for bumps, metalness, roughness and opacity.
- **STL:** the colors that some programs hide in it.
- **PLY:** edges, colors of faces, and more than one image.
- **Gaussian splats:** the fourth degree of the colors in an SPZ, splats that are compressed inside a
  GLB, and other files for them, such as SOG and KSPLAT. A PLY that has the colors of splats but not
  their sizes is shown as points. When a few splats are far away from the rest, the size in the panel
  and the first view leave them out. More than 10 million do not open.

Inside a glTF:

- PNG, JPEG, WebP and KTX2 textures; Draco and Meshopt compression; quantized and sparse data
- Skins, morph targets, and animations with linear, step and cubic spline keys
- Metallic-roughness, unlit and the older specular-glossiness materials
- A clear coat (`KHR_materials_clearcoat`), as of car paint, with its maps and its own normal map
- Glass (`KHR_materials_transmission`), with its thickness and tint (`KHR_materials_volume`), its index
  of refraction (`KHR_materials_ior`) and its maps. Other glass, see-through surfaces and Gaussian
  splats are not seen through it.
- Gaussian splats (`KHR_gaussian_splatting`), also together with other shapes

The Mac app and the page light models with the [built-in room](#use-the-viewer-in-a-page) of the
viewer, so metal mirrors its walls and its glowing panels. They show no shadows. The viewer in a page of your own
can throw them, and can mirror a room of your own or an image of a place. Metal, glass and clear coats
never mirror the shapes around them. A part of a file that cannot be shown is named in the panel. For
files of 3ds Max, Maya, Cinema 4D, SketchUp and for IFC, lens3 says how to export a model that it can
open.

## Use it

You need a Mac with the Xcode command line tools and [mise](https://mise.jdx.dev), which installs
the rest (Rust, Bun, Node, Binaryen) in its usual places, where your other projects find them too.

```sh
mise install
mise exec -- bun install
mise exec -- bun run app      # builds target/lens3.app
mise exec -- bun run models   # makes a few models in .artifacts/models

open -a "$PWD/target/lens3.app" .artifacts/models/crate/crate.obj
```

You can also drop files or a folder on the window, press ⌘O, or use "Open With" in the Finder.
lens3 does not make itself the default app for any file type; macOS picks it on its own only for a
type that no other app opens, such as VRM. The app is about 90 MB: it holds the readers of the CAD
formats packed, and unpacks the one that a file needs. The app is signed only for the
machine it was built on.

When you export over the open file, the Mac app shows the new version and keeps the view, the
animation and the time.

For the browser, run `mise exec -- bun run wasm` once and then `mise exec -- bun run dev`. A
`.gltf` or an OBJ often needs other files: drop them together, or drop the folder. When something
is missing, lens3 shows what it can, names the files, and you can add them later. A file that is not
where the model says is found by its name, and the panel says so. Without a model
at hand, "Try a sample" on the first screen opens a small chair that comes with the page.

| To do this           | Mouse                      | Touch       | Keys on the model |
| -------------------- | -------------------------- | ----------- | ----------------- |
| Turn                 | Drag                       | One finger  | Arrows            |
| Move closer          | Wheel, pinch on a trackpad | Pinch       | `+` and `-`       |
| Move sideways        | Drag with the right button | Two fingers | Shift and arrows  |
| Show the whole model | The button "Fit"           | "Fit"       | `F`               |
| Play and pause       | The button on the left     | The same    | Space             |

## Edit a model

The button "Edit" changes the panel. Press a part, change it, and save everything as a new GLB. The
file that you opened is never changed.

- **Move, turn and resize** a part, a group or the whole model, with the handles or with numbers.
- **Put the model on the floor**, turn it by 90°, and give its size as a number. That is what an STL
  that lies on its side needs.
- **Delete** parts, and change their **color, metal, roughness and opacity**.

| To do this             | Mouse and keys                                           | Touch                            |
| ---------------------- | -------------------------------------------------------- | -------------------------------- |
| Select a part          | Click it, or choose it in the list "Parts"               | Tap it, or "Parts"               |
| Select more, or fewer  | Click with Shift, or turn on "Select several" in "Parts" | "Select several"                 |
| Select a group         | Press its name at the top of the panel                   | The same                         |
| Select the whole model | Click next to it, or Escape                              | Tap next to it, or "Whole model" |
| Move, turn, resize     | Pull an arrow, an arc or the square, or write a number   | The same, in "Numbers"           |
| Turn in steps of 15°   | Hold Shift                                               | –                                |
| Delete                 | Delete or Backspace, or "Delete" next to the name        | "Delete"                         |
| Undo, redo             | ⌘Z, ⇧⌘Z (Ctrl on other systems, Ctrl+Y redoes too)       | The arrows at the top            |
| Save                   | ⌘S (Ctrl+S)                                              | "Save as GLB"                    |

It cannot change single points and faces, add or copy parts, stretch a part in one direction only,
or edit animations and images. Gaussian splats cannot be edited.

What a save keeps:

- **Of a GLB, glTF or VRM:** everything that you did not change, also what lens3 does not show.
  Images and animations stay as they are. A VRM stays a VRM. Only an image that was found by its
  name in another place, and that nothing in the model uses, is not put into the GLB.
- **Of any other format:** what lens3 shows. The panel names what does not get into the GLB, such as
  lights, or the dimensions and the steps of a CAD file.
- What the file says about itself stays in it as well, such as the name of its author and paths on
  their computer. Look at that before you pass a file on.
- A GLB is in meters. For a format without a unit, such as STL, lens3 asks once what its numbers
  are.

## Use the viewer in a page

The viewer works without the app, as the package `lens3`. It is not on npm yet: the first version is
being prepared. Until then, `mise exec -- bun run package` makes the package, a `.tgz` in `.artifacts`
that `npm install <file>` adds to a project. It has everything except the CAD formats, which would make
it about 50 times as large. [CHANGELOG.md](CHANGELOG.md) has what changed in each version.

```js
import { createViewer } from "lens3";

const viewer = await createViewer(document.querySelector("canvas"));
const info = await viewer.load("model.glb");
console.log(info.triangles, viewer.animations);
```

It opens glTF. For the other formats, give it their importers. Each of them is a worker with a
WebAssembly module of its own, and nothing of it is fetched before the first file that needs it:

```js
import fbx from "lens3/importers/fbx";
import mesh from "lens3/importers/mesh"; // OBJ, STL and PLY

const viewer = await createViewer(canvas, { importers: [mesh, fbx] });
```

`lens3/importers/all` is the list of all of them. The others are `3dm`, `3ds`, `3mf`, `abc`, `amf`,
`bvh`, `catia`, `creo`, `dae`, `freecad` (FCStd and BREP), `fusion`, `iges`, `inventor`, `mmd` (PMX and PMD), `nx`,
`off`, `points` (PCD and XYZ), `solidedge`, `solidworks`, `splat` (SPLAT, SPZ, and PLY with splats),
`step`, `usd`, `vox` and `x3d` (VRML and X3D). A page that mostly shows glTF can leave the list
out of its first load: `importers: () => import("lens3/importers/all").then((m) => m.default)` is
called when the first model needs an importer. In the package, there are no `3dm`, `catia`, `creo`,
`freecad`, `fusion`, `iges`, `inventor`, `nx`, `solidedge`, `solidworks` and `step`, and `all` is the
list of the others.

A page that shows nothing but plain GLB and glTF can take the viewer from `lens3/glb`. It is the same,
without the decoders for Draco and KTX2 and without Gaussian splats, so that a bundler does not put
their files (more than 700 KB) next to the page:

```js
import { createViewer } from "lens3/glb";
```

There, a model that needs one of them is a `ViewerError` with the code `part`. With `lens3`, they are
fetched only when a model needs them.

`load` takes a URL, the bytes of a file, or the files that a user chose or dropped. With several
files, it opens the model among them and finds the others by the names that the model has for them:

```js
import { filesFromDrop, modelFiles, withFiles } from "lens3";

input.onchange = () => input.files.length && viewer.load(input.files);
canvas.ondrop = async (e) => {
  e.preventDefault();
  // Folders as well, which `e.dataTransfer.files` does not have
  const model = modelFiles(await filesFromDrop(e.dataTransfer));
  const info = await viewer.load(model);
  // info.missing has the names of files that the model wants. To look in more files:
  // viewer.load(withFiles(model, moreFiles))
};
// Bytes and blobs have no name, and some formats are known by their name only.
await viewer.load(bytes, { name: "scan.xyz" });
```

A model can name any file next to it, and with `../` any other path of the same server. When that is
the server of your own page, the browser sends its cookies along. So be careful with models of
strangers there. Files are not taken from other servers: when the
server redirects the request for one, it is in `info.missing` and in `info.redirected`. The model
itself may be redirected.

`info.elsewhere` names the files that were found by their name only, not where the model says. For
one model, lens3 looks for up to 10,000 names and stops after about 4 GB, or after 512 MB of files
that it already has under another name. The rest counts as missing.

What goes wrong has a code, so that a page can say it in its own words:

```js
import { ViewerError } from "lens3";

try {
  const info = await viewer.load(url, { signal });
  status.textContent = info.missing.length ? `Not found: ${info.missing.join(", ")}` : "";
} catch (e) {
  // Stopped by the signal, or another model was opened in the meantime
  if (signal.aborted || e.name === "AbortError") return;
  if (!(e instanceof ViewerError)) throw e;
  // truncated, format, version, broken, empty, too-large, missing, part, read, gpu, crashed
  status.textContent = e.code === "missing" ? `It needs ${e.files.join(", ")}` : sentences[e.code];
}
```

When a model cannot be shown, the one before it stays. `viewer.dispose()` gives back the memory and
the GPU.

The page can decide about the first view, and how far the controls go:

```js
const home = { yaw: -0.5, pitch: 0.25 };
const viewer = await createViewer(canvas, {
  camera: home,
  controls: {
    yaw: [-1.2, 1.2],
    pitch: [0, 1.35],
    keys: {
      ArrowLeft: (viewer) => viewer.rotate(0.1, 0), // the other way round
      ArrowRight: (viewer) => viewer.rotate(-0.1, 0),
      r: (viewer) => viewer.setCamera(home),
      " ": false, // Space scrolls the page
    },
  },
});
// An exact place, for this model only
const camera = { eye: [0, 1, 4], target: [0, 0.5, 0], fov: 24, near: 0.1, far: 80 };
await viewer.load("model.glb", { camera });
```

`camera` is there from the first frame on, also while the images of the model are still loading. It is
either an exact place, as in `viewer.camera`, or a side to look from with the whole model in view:
`yaw` 0 is from +Z, the front of a glTF, and `pitch` 0 is level, both in radians. The one of
`createViewer` is for every model that `load` gets without a `camera` of its own; with `keep: true`, the
view stays as it is. Without any, `load`
chooses the side and puts the whole model in view.

`controls` are the mouse, touch and keys: `false` for none, or an object that changes some of it. `yaw`
and `pitch` are how far they turn the camera, and `viewer.rotate` keeps to that too. `keys` go by the
`key` of the event; a key with `false` is left to the page. At first, the arrows turn, Shift with the
arrows moves, `+` and `-` zoom, `f` shows everything, and Space plays and pauses.

An app that has a view of its own around the model can set the rest of it:

```js
const viewer = await createViewer(canvas, {
  controls: {
    zoom: [0.5, 2], // from half the distance to twice as far
    pan: false, // the model stays in the middle
    drag: [0.009, 0.007], // radians for each pixel, sideways and up
  },
});
// The first frame has all the images, and the animation where it ends
await viewer.load("model.glb", { waitForImages: true, autoplay: false, time: 0.9 });
```

`zoom` counts from where `load`, `setCamera` or `fit` put the camera last. The mouse, touch, the keys and
`viewer.zoom` keep to it, and with `pan: false` none of them and not `viewer.pan` move the camera
sideways. `drag` is for the mouse and one finger, and 0.008 without a word.

Without `waitForImages`, the shape is there first, and each image as soon as it is decoded. With it, the
model before stays until everything is there. That takes more memory for a moment: all the decoded
images at the same time.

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
`blur` how wide their soft edge is, as a share of the size of the model. Points, lines, Gaussian splats
and what is more than half see-through by its alpha throw no shadow, and none falls on splats. Glass
(`KHR_materials_transmission`) does throw one, as dark as that of any other shape. Shadows are drawn
anew only when something but the camera moves.

Metal has little to mirror in a sky and a ground. `environment` puts a room around the model, with walls
in one color and panels that glow. It lights the model softly from all sides and is mirrored by it, and
is not seen itself:

```js
const viewer = await createViewer(canvas, { environment: {} });
// Later as well, and a room of your own
viewer.setEnvironment({
  color: 0x9a9a98,
  panels: [
    { at: [0, 6, 0], size: [6, 6], intensity: 3 },
    { at: [-6, 2, 3], size: [2, 5], color: 0xffe2c0, intensity: 2 },
  ],
  intensity: 0.9,
});
// Without an argument, there is none, as at first.
viewer.setEnvironment();
```

`{}` is a room that suits most models. Its light takes the place of the sky and the ground, which then
shine only when they are written in `lights`, and not on metal, which mirrors the room alone. The suns
stay as they are. There can be eight panels. Each one faces [0, 0, 0], with its middle `at` a place and
its width and height as `size`. The room is far away: it looks the same from every place in the model, it
does not show the model itself in the metal, and its light throws no shadows. `intensity` is
`environmentIntensity` of three.js. A GPU that cannot draw the room shows the model with the sky and the
ground.

An image of the page's own can take the place of the room: a Radiance file (`.hdr`, with or without
compression) of all around, mapped like an equirectangular texture of three.js. lens3 comes with no
image, and what reads them is loaded only when there is one.

```js
// A URL, a Blob or the bytes of the file
await viewer.setEnvironment({ image: "studio.hdr", intensity: 0.8 });
```

`color` and `panels` are not used then. The image is there when the promise resolves; when
`setEnvironment` is called again before that, the later call wins, and the earlier promise resolves
without doing anything, unlike that of `load`, which rejects. When the image cannot be read,
`setEnvironment` rejects with a `ViewerError` that says why, and the light before stays.
`createViewer` fails in the same way for an image among its options, so a page that should show the
model anyway passes it to `setEnvironment` afterwards. `new Viewer` does not wait for the image: it
starts without one, puts it there when it is read, and sends an `error` event when it cannot be. An image can have at most 8192 × 4096 pixels, and
must not be wider or higher than the largest texture of the GPU.

What is brighter than white is cut off, and a white surface in the sun has no shades left. Tone mapping
brings it back, as in three.js:

```js
const viewer = await createViewer(canvas, { toneMapping: { type: "neutral", exposure: 1.08 } });
// Later as well. Without an argument, there is none, as at first.
viewer.setToneMapping({ type: "linear", exposure: 1.5 });
```

`neutral` is its `NeutralToneMapping`, which leaves most colors as they are, and `linear` its
`LinearToneMapping`, only the exposure. `exposure` is its `toneMappingExposure`, 1 without a word. It is
for everything with a material, also when that takes no light. The background, the grid, the shadow on
the floor and Gaussian splats stay as they are.

All of these options have types with the details.

A page with a Content Security Policy has to allow WebAssembly, the workers, and the requests for the
`.wasm` files and the models:

```
script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; connect-src 'self'
```

`'wasm-unsafe-eval'` does not allow `eval` of JavaScript. Without `worker-src`, the rule for scripts
counts. Add the servers of your models to `connect-src`, and `blob:` when you load from such a URL.

An app with a protocol of its own, such as one made with Electron, also has to let `fetch` use it, and to
send `.wasm` files as `application/wasm`:

```js
protocol.registerSchemesAsPrivileged([
  { scheme: "app", privileges: { standard: true, secure: true, supportFetchAPI: true } },
]);
```

The package has the licenses of the code of others in `NOTICE`. Ship it with your app, together with
`LICENSE`.

`lens3/edit` changes the model that a viewer shows. Like the viewer, it has no buttons of its own.
Here, a click turns a part by 90°:

```js
import { createViewer } from "lens3";
import { startEditor } from "lens3/edit";

const canvas = document.querySelector("canvas");
const viewer = await createViewer(canvas);
await viewer.load("model.glb");
const editor = await startEditor(viewer);
canvas.onclick = (e) => {
  editor.select(editor.pick(e.offsetX, e.offsetY));
  editor.move({ at: editor.middle, axis: [0, 1, 0], angle: Math.PI / 2 });
};
document.querySelector("#undo").onclick = () => editor.undo();
document.querySelector("#save").onclick = () => {
  const glb = editor.toGlb();
  document.querySelector("a[download]").href = URL.createObjectURL(glb);
  // Once it is written where it belongs: `editor.unsaved` is false until the next edit.
  editor.markSaved(glb);
};
```

`select` takes one part, several, or none for the whole model. There are also `parts`, `toggle`,
`remove`, `paint`, `preview` for while something is pulled, and the event `change`. `leftOut` names
the images from `info.elsewhere` that `toGlb` does not save, because nothing uses them. A GLB is in
meters: for a model without a unit, `toGlb({ metersPerUnit: 0.001 })` says that its numbers are
millimeters. What cannot be done is an `EditError` with a code: `no-model`, `splats`, `read`,
`broken`, `no-parts`, `too-large`. An editor is for one model: it is `closed` after another model was shown,
after another `startEditor`, and after `editor.dispose()`, which shows the model as it was opened.

## Use it from Rust

The crates are not on crates.io yet. Every crate in `importers` turns its formats into a GLB, with
no browser and no window:

```rust
use lens3_import_mesh::{Code, convert_file};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    match convert_file("models/crate.obj") {
        // Next to the model: images that are not packed in it are named by their path from there.
        Ok(done) => std::fs::write("models/crate.glb", done.glb)?,
        Err(e) if e.code == Code::TooLarge => eprintln!("too large"),
        Err(e) => return Err(e.into()),
    }
    Ok(())
}
```

`convert_file` reads the model and the files that it names, such as the MTL of an OBJ, and only
below the folder of the model. The model itself may be a link to anywhere, and a pipe or a device
is not read. `convert_with(name, read)` does the same with files from anywhere
else: it calls `read` for every name. `Converted` also says the format, whether the numbers have a
unit, and what of the file is not in the GLB. Built for anything but `wasm32`, the importers do not
depend on `wasm-bindgen`.

### Files from others

`convert_file` takes whatever a file asks for, and a small file can ask for gigabytes. For files that
you did not make, such as uploads, set limits:

```rust
use lens3_import_mesh::{Limits, convert_file_within};

let mut limits = Limits::untrusted(); // 256 files, 128 MiB, unpacked 256 MiB, about 1 GiB of memory
limits.files = 20;
let done = convert_file_within("upload-1/crate.obj", &limits)?;
```

What goes over a limit fails as `Code::TooLarge`, before the memory is taken.
`convert_within(name, &limits, open)` is `convert_with` with limits: `open` gives a `File` or anything
else that is `Read`. The limits are not all that is needed:

- Give every upload a folder of its own, and do not change it meanwhile. A model can read all that is
  in its folder and below. With `Limits::untrusted()` the model itself may not be a link out of it
  either (`limits.links`).
- Convert in a process of its own, with a limit on its memory: the limit here is worked out from what
  the file says, not measured. If it dies, only this file is lost.
- End that process when it takes too long. Nothing here looks at the time.
- Do not build it with `panic = "abort"`. A panic in an importer is a `Code::Broken` failure otherwise,
  but then it ends the process.

### Drawing

`lens3-core` reads glTF and draws it with [glow](https://crates.io/crates/glow): `gltf::Loader`
makes a `Scene` of the files, and `Viewer` draws it. Its `Error` has one of `lens3_core::codes` as
`code`. `crates/web` shows how they are used in a browser.

## What is where

| Folder                                                              | What it is                                                                        |
| ------------------------------------------------------------------- | --------------------------------------------------------------------------------- |
| `crates/core`                                                       | Reads glTF and draws it. Knows nothing about the browser or the Mac               |
| `crates/web`                                                        | The boundary between `core` and JavaScript                                        |
| `crates/draco`                                                      | The Draco decoder, a WebAssembly module of its own                                |
| `packages/viewer`                                                   | The viewer for a canvas: input, files, images, a lost GPU context                 |
| `packages/app`                                                      | The page, the same one in the browser and in the Mac app                          |
| `apps/desktop`                                                      | The Mac app: a window with a `WKWebView`. Runs Blender for BLEND files            |
| `crates/glb-writer`                                                 | Writes GLB, and has what all importers share                                      |
| `importers/mesh`                                                    | Turns OBJ, STL and PLY into GLB                                                   |
| `importers/splat`                                                   | Turns PLY with splats, SPLAT and SPZ into GLB                                     |
| `importers/fbx`                                                     | Turns FBX into GLB, with [ufbx](https://github.com/ufbx/ufbx)                     |
| `importers/usd`, `dae` and `3mf`                                    | Turn USD, DAE and 3MF into GLB, with [baozi](https://crates.io/crates/baozi-core) |
| `crates/uri`                                                        | Reads the two kinds of URI in models                                              |
| `crates/scene-writer`                                               | What those three share: a scene of baozi becomes a GLB                            |
| `crates/packed-text`                                                | Reads text that may be packed, and XML                                            |
| `crates/splats`                                                     | Packs splats for the GPU, for `core` and for `importers/splat`                    |
| `importers/bvh`                                                     | Turns BVH into GLB                                                                |
| `importers/vox`, `3ds`, `mmd`, `points`, `off`, `amf`, `x3d`, `abc` | Turn VOX, 3DS, PMX, PMD, PCD, XYZ, OFF, AMF, VRML, X3D and Alembic into GLB       |
| `importers/step` and the other CAD formats                          | Turn CAD files into GLB, with [cadmpeg](https://crates.io/crates/cadmpeg)         |
| `crates/cad`                                                        | What those share: surfaces become triangles, and parts an assembly                |
| `fixtures`                                                          | Small models for the tests, made by scripts in `scripts`                          |

The Mac app gives the page its files through its own URL scheme. The page can read only the opened
model and files in the folder of that model or below it.

## Work on it

`mise exec -- bun run check` runs lint, types, tests, licenses, the build, and the tests in Chromium
and WebKit. For those, run `mise exec -- bunx playwright install chromium webkit` once. It builds
the WASM with few optimizations, since the CAD formats take long. `mise exec -- bun run check:size`
builds it as it is shipped, and checks how much a visitor loads.

`mise exec -- bun run package` makes the package for npm, a `.tgz` in `.artifacts`, and tries it in an
empty project outside of this folder: the types, and a page that Vite builds. `npm install <file>` adds
it to a project of yours. `package:light` does it with the WASM that is there already, for the tests
only.

The version in `packages/viewer/package.json` stays 0.0.0: that of a release is its tag. The workflow
`release.yml` runs all the tests, makes the next tag, and starts `publish.yml`, which puts the package on
npm and makes the GitHub Release. A change that users notice gets a line under `## Unreleased` in
`CHANGELOG.md`. The Release shows what is there, so after it, change that heading to the version, such as
`## [0.0.1]`, and put a new `## Unreleased` above it.

To add a format, make a crate in `importers` with two functions, and export them with `importer!`:
`deps` names the other files that a file needs, and `convert` turns them into a GLB. Then name it in
`scripts/importers.mjs`, `packages/viewer/src/importers` (with `all.ts`, or `../cad.ts` for CAD) and
`packages/viewer/src/format.ts`. `FORMATS` in `packages/app/src/text.ts`, `is_model` in
`apps/desktop/src/server.rs` and `apps/desktop/Info.plist` have the names of the files.

`fixtures/tube.*` is the same model in every format. `scripts/make-tube.py` makes it with Blender,
and `scripts/make-more-tubes.py` writes the formats that Blender does not.
`fixtures/bracket.*` is the same for CAD, from `scripts/make-cad.py`. `scripts/make-vox.py` makes
`fixtures/house.vox`, and `scripts/splats.mjs` writes `fixtures/splats*`.

Dependencies may only have the licenses listed in `license-allowlist.json`. The check covers npm
packages and crates, and fails for anything else. After a change of the dependencies, run
`mise exec -- bun run notices`.

To check the real app from a script, build it with `node scripts/build-app.mjs --probe`. See
`apps/desktop/src/probe.rs`.

## Issues and security

Issues are welcome. Pull requests are not accepted: see [CONTRIBUTING.md](CONTRIBUTING.md). To report
a weakness in private, see [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE). The licenses of the code of others are in
[THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES).
