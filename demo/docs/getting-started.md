# Getting started

miru3d shows 3D models on a canvas of your page: three lines of code, and the model turns with the mouse, touch and keys.

The viewer works without the app, as the package [`miru3d`](https://www.npmjs.com/package/miru3d) on npm:

```sh
npm install miru3d
```

It is ES modules with types and has no dependencies. Vite 8 needs no settings. To show a GLB, a page loads less than 170 KB with gzip. [CHANGELOG.md](../../CHANGELOG.md) has what changed in each version.

## The first model

```html
<canvas tabindex="0" style="width: 100%; height: 400px"></canvas>
```

```js
import { createViewer } from "miru3d";

const viewer = await createViewer(document.querySelector("canvas"));
const info = await viewer.load("model.glb");
console.log(info.triangles, viewer.animations);
```

Give the canvas a size with CSS: the viewer follows it. With `tabindex`, it can have the focus, which the keys need.

[![](../examples/hello/preview.webp) Run the example: Three lines of code](../examples/hello/)

## Where to go next

- [Open the files of your users](open-files.md), dropped or chosen
- [Show other formats](formats.md) than glTF
- [Light and shadows](light-and-shadows.md), and a room for metal to mirror
- [The camera and the controls](camera-and-controls.md): the first view, and how far it goes
- [Play animations](animation.md) with buttons of your own
- [Change a model and save it](edit.md) as a GLB

All of these options have types with the details. They are in the [reference](https://kmk2t.github.io/miru3d/docs/reference/miru3d.html) too.

## A smaller viewer for GLB

A page that shows nothing but plain GLB and glTF can take the viewer from `miru3d/glb`. It is the same,
without the decoders for Draco and KTX2 and without Gaussian splats, so that a bundler does not put
their files (more than 700 KB) next to the page:

```js
import { createViewer } from "miru3d/glb";
```

There, a model that needs one of them is a `ViewerError` with the code `part`. With `miru3d`, they are
fetched only when a model needs them.
