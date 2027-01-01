# The demo page

One page that shows what miru3d does. It is a project of its own, outside of the workspace, and uses
[miru3d from npm](https://www.npmjs.com/package/miru3d) like any other page would. So it shows what is
released, not what is in `packages`.

```sh
mise exec -- bun install --cwd demo
mise exec -- bun run demo        # http://localhost:5173
mise exec -- bun run demo:test   # builds it, and tries it in Chromium and WebKit
```

`src/text.ts` has every sentence, in English and Japanese. The list of the formats there is the one of
the README in the folder above, and a test compares them.

The models are made in this repository, and have its license:

| File                 | Made by                                                           |
| -------------------- | ----------------------------------------------------------------- |
| `src/dinos.glb`      | `node scripts/make-dinos.mjs`                                     |
| `src/orrery.glb`     | `node scripts/make-orrery.mjs`                                    |
| `src/knot.spz`       | `node scripts/make-models.mjs`, as `.artifacts/models/splats.spz` |
| `fixtures/house.vox` | `node scripts/make-fixtures.mjs`                                  |

The workflow "Pages" puts the page on GitHub Pages. It only runs by hand.
