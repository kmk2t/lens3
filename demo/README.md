# The site

What is at <https://kmk2t.github.io/miru3d/>: a first page to try miru3d, examples that run with their
code next to them, and the docs. It is a project of its own, outside of the workspace, and uses
[miru3d from npm](https://www.npmjs.com/package/miru3d) like any other page would. So it shows what is
released, not what is in `packages`.

```sh
mise exec -- bun install --cwd demo
mise exec -- bun run demo        # http://localhost:5173
mise exec -- bun run demo:check  # types, build, links, and the licenses
mise exec -- bun run demo:test   # builds it, and tries it in Chromium and WebKit
```

| Path                     | What it has                                                              |
| ------------------------ | ------------------------------------------------------------------------ |
| `index.html`, `src`      | The first page. `src/text.ts` has its sentences, `src/look.ts` its light |
| `site`                   | What all pages share: the bar, the theme, the language and the styles    |
| `examples`               | The list of the examples, and a folder for each                          |
| `docs`                   | The guides, in English and in `docs/ja` in Japanese                      |
| `scripts/pages.ts`       | Puts the pages together, for `vite` and `vite build`                     |
| `scripts/docs.ts`        | Turns the guides into pages                                              |
| `scripts/reference.ts`   | Makes the reference from the types of the package                        |
| `scripts/previews.mjs`   | Draws the pictures of the samples and of the examples with miru3d        |
| `readme`                 | The turning picture of the README, which `previews.mjs` draws too        |
| `share.png`              | The picture on the card of a link, which `previews.mjs` draws too        |
| `scripts/check-site.mjs` | Finds broken links, and guides, examples and names that are missing      |
| `tests`                  | The tests in the browsers                                                |

## Add an example

1. Make `examples/<name>/index.html` and `main.ts`, like those of `examples/hello`. The page shows its
   `main.ts` as it is, so write it for a reader.
2. Add it to `examples/list.ts`. The list, the menu and the page take the title and the text from there.
3. Add its picture to `scripts/previews.mjs`, and run `mise exec -- node demo/scripts/previews.mjs <name>`.
4. Add a test to `tests/examples.spec.ts`.

## Add a guide

Write `docs/<name>.md` and `docs/ja/<name>.md`, and add the name to `GUIDES` in `scripts/docs.ts`. Links
between guides are links to the `.md` files, so that they work on GitHub too. The code of
`docs/edit.md` runs in a test of the viewer.

## Models

They are made in this repository, and have its license:

| File                                                  | Made by                                                             |
| ----------------------------------------------------- | ------------------------------------------------------------------- |
| `src/dinos.glb`                                       | `node scripts/make-dinos.mjs`                                       |
| `src/orrery.glb`                                      | `node scripts/make-orrery.mjs`                                      |
| `src/knot.spz`                                        | `node scripts/make-models.mjs`, as `.artifacts/models/splats.spz`   |
| `fixtures/house.vox`                                  | `python3 scripts/make-vox.py`                                       |
| `fixtures/tube.*`                                     | `scripts/make-tube.py` in Blender, and `scripts/make-more-tubes.py` |
| `chair`, `coat`, `glass`, `moves` and `outside` there | `node scripts/make-fixtures.mjs`                                    |

After a model or the light changed, run `mise exec -- node demo/scripts/previews.mjs`. The picture of the
README needs `img2webp` (`brew install webp`); the name `readme` draws only that one.

The workflow "Pages" puts the site on GitHub Pages. It only runs by hand.
