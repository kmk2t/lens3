# miru3d

A small viewer for 3D models on a canvas, drawn with WebAssembly and WebGL2. It has no buttons of its
own and no dependencies, and the code that shows a GLB is less than 170 KB with gzip. The files that
your users open stay in their browser.

**[Try the demo](https://kmk2t.github.io/miru3d/)** · **[Examples](https://kmk2t.github.io/miru3d/examples/)** · **[Docs](https://kmk2t.github.io/miru3d/docs/)**

```sh
npm install miru3d
```

```js
import { createViewer } from "miru3d";

const viewer = await createViewer(document.querySelector("canvas"));
const info = await viewer.load("model.glb");
console.log(info.triangles, viewer.animations);
```

Give the canvas a size with CSS: the viewer follows it. `load` takes a URL, the bytes of a file, or the
files that a user chose or dropped. The model turns with the mouse, touch and keys; the keys need the
focus, so give the canvas a `tabindex="0"`.

## Other formats

It opens GLB, glTF and VRM. For the other formats, give it their importers. Each of them is a worker with
a WebAssembly module of its own, and nothing of it is fetched before the first file that needs it:

```js
import fbx from "miru3d/importers/fbx";
import mesh from "miru3d/importers/mesh"; // OBJ, STL and PLY

const viewer = await createViewer(canvas, { importers: [mesh, fbx] });
```

`miru3d/importers/all` is the list of all of them: `3ds`, `3mf`, `abc`, `amf`, `bvh`, `dae`, `fbx`,
`mesh`, `mmd` (PMX and PMD), `off`, `points` (PCD and XYZ), `splat` (SPLAT, SPZ, and PLY with splats),
`usd`, `vox` and `x3d` (VRML and X3D).

## Only GLB

A page that shows nothing but plain GLB and glTF can take the viewer from `miru3d/glb`. It is the same,
without the decoders for Draco and KTX2 and without Gaussian splats, so that a bundler does not put
their files (more than 700 KB) next to the page:

```js
import { createViewer } from "miru3d/glb";
```

There, a model that needs one of them is a `ViewerError` with the code `part`. With `miru3d`, they are
fetched only when a model needs them.

## What else it does

- [Open files](https://kmk2t.github.io/miru3d/docs/open-files.html): dropped or chosen ones, those that are missing, and limits
- [Camera and controls](https://kmk2t.github.io/miru3d/docs/camera-and-controls.html): the first view, how far it goes, and the keys
- [Animation](https://kmk2t.github.io/miru3d/docs/animation.html) with buttons of your own
- [Light and shadows](https://kmk2t.github.io/miru3d/docs/light-and-shadows.html): suns, soft shadows, a room or a photo to mirror,
  and tone mapping
- [Edit and save](https://kmk2t.github.io/miru3d/docs/edit.html): `miru3d/edit` moves, paints and deletes parts of the model that a
  viewer shows, and saves it as a GLB
- [Errors](https://kmk2t.github.io/miru3d/docs/errors.html) and their codes

What is shown of each format, and what is not, is in the
[README of the repository](https://github.com/kmk2t/miru3d#what-it-opens).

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
The [reference](https://kmk2t.github.io/miru3d/docs/reference/miru3d.html) has them all.

## Questions and bugs

[Open an issue](https://github.com/kmk2t/miru3d/issues). To report a weakness in security in private, see
[SECURITY.md](https://github.com/kmk2t/miru3d/blob/main/SECURITY.md). [What changed](https://github.com/kmk2t/miru3d/blob/main/CHANGELOG.md) in each version.

## License

[MIT](https://github.com/kmk2t/miru3d/blob/main/LICENSE). The licenses of the code of others,
most of it inside the `.wasm` files, are in `NOTICE`. **Ship `LICENSE` and `NOTICE` with your app.** Tools that
collect the licenses of packages find them by these names; check that yours takes `NOTICE` too.
