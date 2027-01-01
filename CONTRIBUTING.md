# Contributing

Issues are welcome: bug reports, files that do not open or look wrong, and ideas. Please write them
in English or Japanese.

**Pull requests are not accepted.** To suggest a change, open an issue and describe it.

For a bug, say which format it is, which program wrote the file, and what you expected to see. Attach
a model only if you are allowed to share it. Everyone can read an issue and its files.

For a weakness in security, do not open an issue. See [SECURITY.md](SECURITY.md).

The rest of this page is how the repository is built, tested and released.

## Development

You need a Mac with the Xcode command line tools and [mise](https://mise.jdx.dev), which installs the
rest (Rust, Bun, Node, Binaryen).

```sh
mise install
mise exec -- bun install
mise exec -- bun run wasm      # once, and after a change in the crates
mise exec -- bun run dev       # the app in the browser
mise exec -- bun run app       # the Mac app, as target/miru3d.app
mise exec -- bun run models    # makes a few models in .artifacts/models
```

`mise exec -- bun run check` runs lint, types, tests, licenses, the build, and the tests in Chromium
and WebKit. For those, run `mise exec -- bunx playwright install chromium webkit` once. It builds the
WASM with few optimizations, which takes less time. `mise exec -- bun run check:size` builds it as it
is shipped, and checks how much a visitor loads.

`mise exec -- bun run doc` makes the reference of the crates with rustdoc, and fails on a warning. Its
examples, and the Rust examples of the README files, run or compile with `cargo test`.

`mise exec -- bun run bench` measures how long it takes to open files and to draw a frame, and the
memory, next to a page that does the same with three.js. [bench](bench/README.md) has the numbers of
now and how they are measured.

`mise exec -- bun run package` makes the package for npm, a `.tgz` in `.artifacts`, and tries it in an
empty project outside of this folder: the types, and a page that Vite builds. `npm install <file>` adds
it to a project of yours. `package:light` does it with the WASM that is there already, for the tests
only.

To check the real app from a script, build it with `node scripts/build-app.mjs --probe`. See
[`apps/desktop/src/probe.rs`](apps/desktop/src/probe.rs).

The site, with its examples and docs, is a project of its own: see [demo](demo/README.md).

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
| `crates/readme`                                                     | Compiles the Rust examples of the README files, as tests                          |
| `importers/bvh`                                                     | Turns BVH into GLB                                                                |
| `importers/vox`, `3ds`, `mmd`, `points`, `off`, `amf`, `x3d`, `abc` | Turn VOX, 3DS, PMX, PMD, PCD, XYZ, OFF, AMF, VRML, X3D and Alembic into GLB       |
| `demo`                                                              | The site: the first page, the examples and the docs. It uses miru3d from npm      |
| `fixtures`                                                          | Small models for the tests, made by scripts in `scripts`                          |

The Mac app gives the page its files through its own URL scheme. The page can read only the opened
model and files in the folder of that model or below it.

## Add a format

Make a crate in `importers` with two functions, and export them with `importer!`: `deps` names the
other files that a file needs, and `convert` turns them into a GLB. Then name it in
`scripts/importers.mjs`, `packages/viewer/src/importers` (with `all.ts`) and
`packages/viewer/src/format.ts`. `FORMATS` in `packages/app/src/text.ts`, `is_model` in
`apps/desktop/src/server.rs` and `apps/desktop/Info.plist` have the names of the files.

## Test models

`fixtures/tube.*` is the same model in every format. `scripts/make-tube.py` makes it with Blender,
and `scripts/make-more-tubes.py` writes the formats that Blender does not.
`scripts/make-bracket.py` makes `fixtures/bracket.glb`, `scripts/make-vox.py` makes
`fixtures/house.vox`, and `scripts/splats.mjs` writes `fixtures/splats*`.

## Dependencies

Dependencies may only have the licenses listed in `license-allowlist.json`. The check covers npm
packages and crates, and fails for anything else. After a change of the dependencies, run
`mise exec -- bun run notices`.

## Releasing

For maintainers. A change that users notice gets a line under `## Unreleased` in
[CHANGELOG.md](CHANGELOG.md).

The version in `packages/viewer/package.json` stays 0.0.0: that of a release is its tag. Run the
workflow `release.yml` on `main`:

```sh
gh workflow run release.yml --ref main -f bump=patch   # or minor, or major
```

It runs all the tests, makes the next tag, and starts `publish.yml`, which puts the package on npm and
makes the GitHub Release. The Release shows what is under `## Unreleased`, so after it, change that
heading to the version, such as `## [0.0.1]`, and put a new `## Unreleased` above it.

The site uses the released package. To show a new version there, raise `miru3d` in
`demo/package.json`, and run the workflow "Pages", which only runs by hand.
