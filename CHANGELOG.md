# Changelog

What changed in each version of [`lens3`](https://www.npmjs.com/package/lens3), the viewer for a
canvas. While it is 0.x, any version may change how it is called; such a change is marked **Breaking**.

## Unreleased

The first version on npm.

- **The viewer.** `createViewer(canvas)` shows a 3D model on a canvas, with WebGL2 and a renderer in
  WebAssembly. `load` takes a URL, the bytes of a file, or the files that a user chose or dropped. It
  plays animations, shows skins and morph targets, and comes back after a lost GPU context.
- **Formats.** GLB, glTF and VRM, with Draco, meshopt, KTX2 and WebP. With their importers from
  `lens3/importers/*`: FBX, USD, DAE, OBJ, STL, PLY, 3MF, 3DS, BVH, VOX, PMX, PMD, PCD, XYZ, OFF, AMF,
  VRML, X3D, Alembic, and Gaussian splats as PLY, SPLAT and SPZ. Each importer is fetched when the
  first file needs it. The CAD formats are not in the package.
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
- **`lens3/glb`.** The same viewer for pages that show only plain GLB and glTF, without the files for
  Draco, KTX2 and Gaussian splats.
- **`lens3/edit`.** Moves, paints and deletes parts of a model, and saves it as a GLB.
- ES modules with types and no dependencies. Vite 8 needs no settings for the workers and `.wasm` files.
