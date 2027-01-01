# miru3d

A small viewer for 3D models, for the Mac and the browser. Open a file, look at it from all sides,
and check its size, triangles, bones, animations and textures before you put it into a game.

[日本語](README.ja.md)

- **Fast to open.** The renderer is Rust compiled to WebAssembly, drawn with WebGL2.
- **Small.** The Mac app uses the web view of macOS; it does not carry a browser. The code that
  shows a GLB is less than 170 KB with gzip.
- **Private.** The files are never uploaded. The page opens them itself and talks to no server.
- **More loads on demand.** Draco, KTX2, FBX, USD, DAE, 3MF, BVH, VOX, 3DS, MMD, PCD with XYZ, OFF,
  AMF, VRML with X3D, Alembic, Gaussian splats and the group of OBJ, STL and PLY have parts of their
  own. They are fetched only when you open such a file.

## What it opens

| Format         | What is shown                                                                                                            | Unit and axes                                   |
| -------------- | ------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------- |
| GLB, glTF, VRM | See below. A VRM is shown as the glTF inside it                                                                          | Meters                                          |
| FBX            | Skins, morph targets, animations, colors and images, also packed                                                         | In meters with Y up, whatever the file uses     |
| USD, USDZ      | Skins, morph targets, animations, materials, images, references                                                          | In meters with Y up, whatever the file uses     |
| DAE            | Skins, morph targets, animations, colors and images                                                                      | In meters with Y up, whatever the file uses     |
| 3MF            | Parts put together, with their colors and images                                                                         | In meters, turned from Z up to Y up             |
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
since a save has them too. In a browser, or without Blender, miru3d says how to export the file.

Before it starts Blender, the app checks that the Blender Foundation signed it. For any other one,
such as a Blender that you built yourself, it shows where that is and asks, once until the app ends.
There is no limit for the time, as a large scene can take long: "Cancel" ends Blender.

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
  miru3d tells colors and normals from their size.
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

The Mac app and the page light models with the [built-in room](demo/docs/light-and-shadows.md#a-room-around-the-model) of the
viewer, so metal mirrors its walls and its glowing panels. They show no shadows. The viewer in a page of your own
can throw them, and can mirror a room of your own or an image of a place. Metal, glass and clear coats
never mirror the shapes around them. A part of a file that cannot be shown is named in the panel. For
files of 3ds Max, Maya, Cinema 4D, SketchUp and for IFC, miru3d says how to export a model that it can
open.

## Use it

You need a Mac with the Xcode command line tools and [mise](https://mise.jdx.dev), which installs
the rest (Rust, Bun, Node, Binaryen) in its usual places, where your other projects find them too.

```sh
mise install
mise exec -- bun install
mise exec -- bun run app      # builds target/miru3d.app
mise exec -- bun run models   # makes a few models in .artifacts/models

open -a "$PWD/target/miru3d.app" .artifacts/models/crate/crate.obj
```

You can also drop files or a folder on the window, press ⌘O, or use "Open With" in the Finder.
miru3d does not make itself the default app for any file type; macOS picks it on its own only for a
type that no other app opens, such as VRM. The app is about 7 MB, and is signed only for the
machine it was built on.

When you export over the open file, the Mac app shows the new version and keeps the view, the
animation and the time.

For the browser, run `mise exec -- bun run wasm` once and then `mise exec -- bun run dev`. A
`.gltf` or an OBJ often needs other files: drop them together, or drop the folder. When something
is missing, miru3d shows what it can, names the files, and you can add them later. A file that is not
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

- **Of a GLB, glTF or VRM:** everything that you did not change, also what miru3d does not show.
  Images and animations stay as they are. A VRM stays a VRM. Only an image that was found by its
  name in another place, and that nothing in the model uses, is not put into the GLB.
- **Of any other format:** what miru3d shows. The panel names what does not get into the GLB, such as
  lights.
- What the file says about itself stays in it as well, such as the name of its author and paths on
  their computer. Look at that before you pass a file on.
- A GLB is in meters. For a format without a unit, such as STL, miru3d asks once what its numbers
  are.

## Use the viewer in a page

The viewer works without the app, as the package [`miru3d`](https://www.npmjs.com/package/miru3d) on npm:

```sh
npm install miru3d
```

```js
import { createViewer } from "miru3d";

const viewer = await createViewer(document.querySelector("canvas"));
const info = await viewer.load("model.glb");
console.log(info.triangles, viewer.animations);
```

The model turns with the mouse, touch and keys. The rest is in the [docs](https://kmk2t.github.io/miru3d/docs/), and in
[examples](https://kmk2t.github.io/miru3d/examples/) that run with their code next to them:

- [Getting started](https://kmk2t.github.io/miru3d/docs/), and a smaller viewer for GLB alone
- [Open files](https://kmk2t.github.io/miru3d/docs/open-files.html): dropped or chosen ones, those that are missing, and limits
- [Formats](https://kmk2t.github.io/miru3d/docs/formats.html) other than glTF, and their importers
- [Light and shadows](https://kmk2t.github.io/miru3d/docs/light-and-shadows.html), a room or a photo to mirror, and tone mapping
- [Camera and controls](https://kmk2t.github.io/miru3d/docs/camera-and-controls.html): the first view, limits and keys
- [Animation](https://kmk2t.github.io/miru3d/docs/animation.html) with buttons of your own
- [Edit and save](https://kmk2t.github.io/miru3d/docs/edit.html) a model as a GLB
- [Errors](https://kmk2t.github.io/miru3d/docs/errors.html) and their codes
- [CSP and Electron](https://kmk2t.github.io/miru3d/docs/csp-and-electron.html), and the licenses to ship
- The reference: [`miru3d`](https://kmk2t.github.io/miru3d/docs/reference/miru3d.html), [`miru3d/edit`](https://kmk2t.github.io/miru3d/docs/reference/edit.html),
  [`miru3d/glb`](https://kmk2t.github.io/miru3d/docs/reference/glb.html) and [`miru3d/importers`](https://kmk2t.github.io/miru3d/docs/reference/importers.html)

The guides are in [`demo/docs`](demo/docs) too.

[CHANGELOG.md](CHANGELOG.md) has what changed in each version.

## Use it from Rust

The crates are not on crates.io yet. Every crate in `importers` turns its formats into a GLB, with
no browser and no window:

```rust
use miru3d_import_mesh::{Code, convert_file};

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
use miru3d_import_mesh::{Limits, convert_file_within};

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

`miru3d-core` reads glTF and draws it with [glow](https://crates.io/crates/glow): `gltf::Loader`
makes a `Scene` of the files, and `Viewer` draws it. Its `Error` has one of `miru3d_core::codes` as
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
| `crates/meshopt`                                                    | Unpacks meshopt, for `core`                                                       |
| `crates/memory`                                                     | How the WebAssembly modules take memory                                           |
| `crates/scene-writer`                                               | What those three share: a scene of baozi becomes a GLB                            |
| `crates/packed-text`                                                | Reads text that may be packed, and XML                                            |
| `crates/splats`                                                     | Packs splats for the GPU, for `core` and for `importers/splat`                    |
| `importers/bvh`                                                     | Turns BVH into GLB                                                                |
| `importers/vox`, `3ds`, `mmd`, `points`, `off`, `amf`, `x3d`, `abc` | Turn VOX, 3DS, PMX, PMD, PCD, XYZ, OFF, AMF, VRML, X3D and Alembic into GLB       |
| `demo`                                                              | The site: the first page, the examples and the docs. It uses miru3d from npm      |
| `fixtures`                                                          | Small models for the tests, made by scripts in `scripts`                          |

The Mac app gives the page its files through its own URL scheme. The page can read only the opened
model and files in the folder of that model or below it.

## Work on it

`mise exec -- bun run check` runs lint, types, tests, licenses, the build, and the tests in Chromium
and WebKit. For those, run `mise exec -- bunx playwright install chromium webkit` once. It builds
the WASM with few optimizations, which takes less time. `mise exec -- bun run check:size`
builds it as it is shipped, and checks how much a visitor loads.

`mise exec -- bun run bench` measures how long it takes to open files and to draw a frame, and the
memory, next to a page that does the same with three.js. [bench](bench/README.md) has the numbers of
now and how they are measured.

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
`scripts/importers.mjs`, `packages/viewer/src/importers` (with `all.ts`) and
`packages/viewer/src/format.ts`. `FORMATS` in `packages/app/src/text.ts`, `is_model` in
`apps/desktop/src/server.rs` and `apps/desktop/Info.plist` have the names of the files.

`fixtures/tube.*` is the same model in every format. `scripts/make-tube.py` makes it with Blender,
and `scripts/make-more-tubes.py` writes the formats that Blender does not.
`scripts/make-bracket.py` makes `fixtures/bracket.glb`, `scripts/make-vox.py` makes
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
