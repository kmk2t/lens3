# Changelog

What changed in each version of [`miru3d`](https://www.npmjs.com/package/miru3d), the viewer for a
canvas. While it is 0.x, any version may change how it is called; such a change is marked **Breaking**.

## Unreleased

## [0.0.3]

- **Faster again.** A frame of a model with thousands of parts takes about an eighth of the time, because
  parts with the same material or shape are drawn in one call. OBJ and files with base64 open in about a
  sixth of the time, and PLY, STL, FBX, meshopt and Gaussian splats in about half or less.
  Most other files open 10 to 40% faster. Frames in which morph targets move take about 30% less, and
  such models take some milliseconds longer to open. Of two surfaces in exactly the same place, the later
  one is still the one that is seen.
- The first load is 14 KB larger (gzip), and the importers are a little smaller.

## [0.0.2]

- **Faster.** A model with many kinds of material is there in less than half the time, because the GPU
  builds all shaders at once. Parts that share their vertices, models with many Draco parts, meshopt and
  FBX open in about half the time or less, and OBJ, STL, PLY, USD, DAE and 3MF in 15 to 40% less.
  Frames in which morph targets move take about half the time.
- The Draco and KTX2 decoders run in up to four workers instead of one.

## [0.0.1]

The first version on npm.

- **The viewer.** `createViewer(canvas)` shows a 3D model on a canvas, with WebGL2 and a renderer in
  WebAssembly. `load` takes a URL, the bytes of a file, or the files that a user chose or dropped. It
  plays animations, shows skins and morph targets, and comes back after a lost GPU context.
- **Formats.** GLB, glTF and VRM, with Draco, meshopt, KTX2 and WebP. With their importers from
  `miru3d/importers/*`: FBX, USD, DAE, OBJ, STL, PLY, 3MF, 3DS, BVH, VOX, PMX, PMD, PCD, XYZ, OFF, AMF,
  VRML, X3D, Alembic, and Gaussian splats as PLY, SPLAT and SPZ. Each importer is fetched when the
  first file needs it.
- **Materials.** Metallic-roughness, unlit, the older specular-glossiness, a clear coat
  (`KHR_materials_clearcoat`), as of car paint, and glass (`KHR_materials_transmission`,
  `KHR_materials_volume` and `KHR_materials_ior`). Other glass, see-through surfaces and Gaussian splats
  are not seen through it.
- **Light and shadows.** `lights` and `setLights` set the sky, the ground and up to four suns, with the
  numbers of three.js. `shadows` and `setShadows` turn on soft shadows on the model and on a floor.
- **A room around the model.** `environment` and `setEnvironment` light the model softly from all sides
  and give metal something to mirror: a room that is built in, or one with walls and glowing panels of
  your own. Without them, there is none.
- **An image around the model.** `environment: { image }` takes a Radiance file (`.hdr`) of the page's
  own in the place of the room. None comes with the package.
- **Tone mapping.** `toneMapping` and `setToneMapping` bring what is brighter than white back, with the
  neutral curve and the exposure of three.js. Without them, there is none.
- **The first frame.** `camera` is an exact place or a side to look from, for every model or for one
  `load`, and it is there from the first frame on. So is the `time` of the animation, and with
  `waitForImages`, the model is only shown together with all of its images.
- **Controls.** `controls` limits how far the mouse, touch and keys turn the camera and how close they
  bring it, sets how fast a drag turns it, keeps it from moving sideways, changes or removes single keys,
  or turns all of it off.
- **`miru3d/glb`.** The same viewer for pages that show only plain GLB and glTF, without the files for
  Draco, KTX2 and Gaussian splats.
- **`miru3d/edit`.** Moves, paints and deletes parts of a model, and saves it as a GLB.
- ES modules with types and no dependencies. Vite 8 needs no settings for the workers and `.wasm` files.
