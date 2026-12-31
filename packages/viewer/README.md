# lens3

A small viewer for 3D models on a canvas. The renderer is Rust compiled to WebAssembly, drawn with
WebGL2. It has no buttons of its own and no dependencies, and the code that shows a GLB is less than
170 KB with gzip.

It is not on npm yet: the first version is being prepared. Until then, the
[repository](https://github.com/kmk2t/lens3#use-the-viewer-in-a-page) says how to make the package.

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

## Only GLB

A page that shows nothing but plain GLB and glTF can take the viewer from `lens3/glb`. It is the same,
without the decoders for Draco and KTX2 and without Gaussian splats, so that a bundler does not put
their files (more than 700 KB) next to the page:

```js
import { createViewer } from "lens3/glb";
```

There, a model that needs one of them is a `ViewerError` with the code `part`. With `lens3`, they are
fetched only when a model needs them.

## The first view and the controls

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

## Materials

These materials are drawn as the file says, without any option: metallic-roughness, unlit and the older
specular-glossiness materials, a clear coat (`KHR_materials_clearcoat`), as of car paint, with its
maps and its own normal map, and glass. A clear coat mirrors the suns, and the room or else the sky and
the ground. What a file has and the viewer does not show is in `info.ignored`.

Glass is `KHR_materials_transmission`, with the thickness and the tint of `KHR_materials_volume`, the
index of refraction of `KHR_materials_ior`, and their maps. What is behind it is bent, softer the
rougher the glass is, and tinted. It is what the canvas shows there:

- Other glass, see-through surfaces and Gaussian splats are not seen through it, and neither is the far
  side of the same glass.
- What is outside of the canvas cannot be seen through the glass at its edge.
- On a canvas without a `background`, the page is seen through the glass, neither bent nor soft, and
  tinted as on a white page.

## Edit a model

`lens3/edit` moves, paints and deletes parts of the model that a viewer shows, and saves it as a GLB.

## Bundlers

The package is made of ES modules that find their workers and `.wasm` files with
`new URL("…", import.meta.url)`. Vite 8 needs no settings for that, neither for `vite dev` nor for
`vite build`.

## Content Security Policy and Electron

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

## TypeScript

The types are in the package, for `moduleResolution` `bundler`, `node16`, `nodenext` and `node`.

## More

The [README of the repository](https://github.com/kmk2t/lens3#use-the-viewer-in-a-page) shows how to
open dropped files and folders, what goes wrong and with which code, how to edit, and what of each
format is not shown.

## License

[MIT](https://github.com/kmk2t/lens3/blob/main/LICENSE). The licenses of the code of others,
most of it inside the `.wasm` files, are in `NOTICE`. **Ship `LICENSE` and `NOTICE` with your app.** Tools that
collect the licenses of packages find them by these names; check that yours takes `NOTICE` too.
