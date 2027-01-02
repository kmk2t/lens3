# Benchmark

`mise exec -- bun run bench` measures what someone waits for, in Chromium on this computer, next to a
page that does the same with [three.js](https://threejs.org). It builds the WASM as it is shipped, makes
the models in `.artifacts/bench`, and takes about five minutes. Run `mise exec -- bunx playwright install
chromium` once before.

It prints the tables below, and what got faster or slower than the numbers in `results.json`. To look at
something again and again while you work on it, build the WASM once and name the models:

```sh
mise exec -- bun run wasm
mise exec -- node bench/run.mjs --only draco,draco-parts --no-three
```

- `--only` takes the names in `models.mjs`, and `first` for the first page.
- `--runs` tells how often everything is measured. The default is 3.
- `--save` writes the numbers to `results.json` and into this file. Do that after a change that made
  something faster or slower, on a computer that does nothing else.

The time depends on the computer, so no test fails because of it, and CI does not run this. Tests count
the work instead, which is the same everywhere: see `tests/viewer.spec.ts`.

## What the numbers are

- **The first page**: from the moment the address is opened until a small model is on the screen, in a
  new browser, without the time for the network. The shaders are new to the system each time, as they
  are for someone who comes for the first time. The download is every script and WASM that this takes.
- **Open**: from the bytes of the file until the GPU has drawn the first frame with all the images, in a
  new page.
- **Page stands still**: the longest time in which the page did not answer while it opened the file.
  Less than 50 ms shows as 0.
- **Memory**: what the browser counts for the page and its workers afterwards, without what is on the GPU.
  The memory of WASM never shrinks, so this has what the loading took at most.
- **Frame**: one frame of 1280 × 720 until the GPU is done, and the part of it in which the page works.
  The camera turns around the model, or the model moves when it has an animation.
- **WebGL calls**: how many calls one frame makes.

Something is worth a look when it takes more than 1.5 times as long as with three.js, when four times as
much takes more than six times as long, or when a frame takes more than the 16.7 ms that a screen with
60 Hz gives it.

## What is still slow

- **OBJ** is a text, and where a number starts is known only when the one before it has been read. One
  core without SIMD needs about 75 ms at best for the 96 MB of the large one, by an estimate. Sharing the
  lines between workers is what could still make it faster.
- **USD** takes 1.3 to 1.4 times as long as with three.js. Most of that is the library that reads the
  text.
- **Draco** in one large part takes about as long as with three.js. Nearly all of it is the library that
  decodes it, on one core: a part cannot be shared between workers.
- **Many kinds of material** still stop the page for more than half a second the first time. It waits for the GPU,
  which builds one shader for each kind.
- **Thousands of parts** are drawn together when they have the same material or the same shape. A part
  whose box meets the box of another one that would then be drawn after it instead of before keeps its
  place, so that of two surfaces in the same place the same one is seen. Models whose parts lie in each
  other therefore need more calls.

## What made the loops fast

A browser starts a function of a WASM with slow machine code, and takes the fast one only when the
function is called again. A loop over millions of vertices that is called once stays slow to its end.
So the loops that matter do a few thousand at a time, in a function of their own that is not inlined: see
`STEP` in `crates/core/src/array.rs`.

## The numbers now

<!-- results -->

Apple M1 Max, Chromium 161.0.8219.4, the median of 5 runs. The first number is miru3d, the second three.js.

**The first page**

|                              | miru3d | three.js |
| ---------------------------- | -----: | -------: |
| until the model is there, ms |    224 |      264 |
| download, gzip               | 171 KB |   180 KB |

**Opening a file**, in ms, and the memory after it

|                                                                  | open | three.js | page stands still | three.js | memory | three.js |
| ---------------------------------------------------------------- | ---: | -------: | ----------------: | -------: | -----: | -------: |
| a shape of 2,000 triangles                                       |  8.2 |       18 |               0.0 |      0.0 |  35 MB |    37 MB |
| one shape of 1M triangles                                        |   25 |       35 |               0.0 |      0.0 |  63 MB |    65 MB |
| … 4M                                                             |   73 |       85 |                73 |       81 | 147 MB |   149 MB |
| 2,000 parts with 40 materials                                    |   40 |      111 |               0.0 |      108 |  47 MB |    57 MB |
| … 8,000                                                          |  120 |      403 |               120 |      399 |  85 MB |   113 MB |
| 2,000 nodes that show the same shape                             |   15 |       42 |               0.0 |      0.0 |  35 MB |    40 MB |
| … 8,000                                                          |   24 |       91 |               0.0 |       88 |  35 MB |    49 MB |
| 200 parts that name the vertices of a whole of 400,000 triangles |   47 |       34 |               0.0 |      0.0 |  46 MB |    49 MB |
| … 800                                                            |   59 |       49 |                58 |      0.0 |  46 MB |    51 MB |
| 10 bodies with 100 bones and 20,000 triangles each, moving       |   27 |       94 |               0.0 |       90 |  44 MB |    50 MB |
| … 40                                                             |   72 |      556 |                72 |      552 |  71 MB |    84 MB |
| a face of 40,000 triangles with 52 expressions, moving           |   24 |       63 |               0.0 |       60 |  61 MB |   104 MB |
| … 160,000                                                        |   62 |      155 |                61 |      151 | 140 MB |   278 MB |
| 12 images of 2048 × 2048                                         |   92 |      393 |               0.0 |      355 |  38 MB |    38 MB |
| 32 kinds of material                                             |  999 |    2,312 |               619 |    2,305 |  35 MB |    38 MB |
| Draco, 1M triangles in one part                                  |  299 |      273 |               0.0 |      0.0 |  36 MB |    66 MB |
| Draco, 500 parts of 1,000 triangles                              |   70 |       85 |               0.0 |      0.0 |  37 MB |    58 MB |
| … 2,000                                                          |  189 |      236 |                61 |       76 |  44 MB |   109 MB |
| meshopt, 1M triangles                                            |   41 |       47 |               0.0 |      0.0 |  44 MB |    65 MB |
| a .gltf with its data as base64, 1M triangles                    |   57 |      432 |                57 |      272 |  72 MB |   102 MB |
| OBJ, 250,000 triangles                                           |   77 |      345 |               0.0 |      342 |  66 MB |    61 MB |
| … 1M                                                             |  248 |    1,419 |               0.0 |    1,416 | 163 MB |   133 MB |
| STL, 250,000 triangles                                           |   32 |       42 |               0.0 |      0.0 |  56 MB |    55 MB |
| … 1M                                                             |   73 |      107 |               0.0 |      104 | 121 MB |   109 MB |
| PLY, 250,000 triangles                                           |   33 |       57 |               0.0 |       54 |  47 MB |    43 MB |
| … 1M                                                             |   72 |      155 |               0.0 |      153 |  84 MB |    61 MB |
| FBX, 250,000 triangles                                           |   48 |      123 |               0.0 |      119 |  50 MB |    65 MB |
| … 1M                                                             |  126 |      394 |               0.0 |      391 |  95 MB |   158 MB |
| DAE, 100,000 triangles                                           |   78 |      109 |               0.0 |      105 |  43 MB |    44 MB |
| … 400,000                                                        |  225 |      430 |               0.0 |      428 |  70 MB |    66 MB |
| 3MF, 100,000 triangles                                           |  130 |      333 |               0.0 |      331 |  38 MB |    39 MB |
| … 400,000                                                        |  432 |    1,389 |               0.0 |    1,386 |  47 MB |    44 MB |
| USDA, 100,000 triangles                                          |  169 |      121 |               0.0 |      117 |  43 MB |    44 MB |
| … 400,000                                                        |  553 |      419 |               0.0 |      416 |  67 MB |    66 MB |
| 250,000 Gaussian splats                                          |   65 |        – |               0.0 |        – |  60 MB |        – |
| … 1M                                                             |  149 |        – |                61 |        – | 135 MB |        – |

**One frame** while the camera turns or the model moves, in ms

|                                                                  | frame | three.js | of it the page | three.js | WebGL calls | three.js |
| ---------------------------------------------------------------- | ----: | -------: | -------------: | -------: | ----------: | -------: |
| a shape of 2,000 triangles                                       |   0.7 |      0.8 |            0.0 |      0.0 |          38 |        6 |
| one shape of 1M triangles                                        |   1.8 |      1.9 |            0.0 |      0.1 |          38 |        6 |
| … 4M                                                             |   2.1 |      2.3 |            0.0 |      0.1 |          38 |        6 |
| 2,000 parts with 40 materials                                    |   1.7 |      8.2 |            0.1 |      3.5 |         235 |    6,084 |
| … 8,000                                                          |   2.8 |       33 |            0.1 |       22 |         235 |   24,084 |
| 2,000 nodes that show the same shape                             |   1.8 |      3.9 |            0.0 |      1.6 |          38 |    4,004 |
| … 8,000                                                          |   2.8 |       11 |            0.0 |      6.9 |          38 |   16,004 |
| 200 parts that name the vertices of a whole of 400,000 triangles |   1.6 |      1.9 |            0.1 |      0.3 |         377 |      405 |
| … 800                                                            |   2.4 |      3.7 |            0.2 |      0.9 |       1,112 |    1,605 |
| 10 bodies with 100 bones and 20,000 triangles each, moving       |   1.6 |      1.9 |            0.4 |      0.6 |          62 |       71 |
| … 40                                                             |   4.0 |      4.8 |            1.8 |      2.2 |         122 |      281 |
| a face of 40,000 triangles with 52 expressions, moving           |   1.6 |      1.8 |            0.7 |      0.1 |          42 |        3 |
| … 160,000                                                        |   3.9 |      2.5 |            2.4 |      0.1 |          42 |        3 |
| 12 images of 2048 × 2048                                         |   0.8 |      0.9 |            0.0 |      0.1 |         107 |       40 |
| 32 kinds of material                                             |   1.1 |      1.1 |            0.1 |      0.1 |         536 |      231 |
| Draco, 1M triangles in one part                                  |   1.7 |      1.9 |            0.0 |      0.1 |          38 |        6 |
| Draco, 500 parts of 1,000 triangles                              |   1.4 |      3.3 |            0.0 |      0.7 |          38 |    1,504 |
| … 2,000                                                          |   1.9 |      9.8 |            0.0 |      3.8 |          41 |    6,004 |
| meshopt, 1M triangles                                            |   1.8 |      2.0 |            0.0 |      0.1 |          38 |        6 |
| a .gltf with its data as base64, 1M triangles                    |   1.8 |      1.9 |            0.0 |      0.1 |          38 |        6 |
| OBJ, 250,000 triangles                                           |   1.2 |      1.5 |            0.0 |      0.0 |          37 |        6 |
| … 1M                                                             |   2.2 |      2.9 |            0.0 |      0.1 |          37 |        6 |
| STL, 250,000 triangles                                           |   1.6 |      1.6 |            0.0 |      0.1 |          37 |        6 |
| … 1M                                                             |   2.3 |      2.4 |            0.0 |      0.1 |          37 |        6 |
| PLY, 250,000 triangles                                           |   1.2 |      1.3 |            0.0 |      0.1 |          37 |        6 |
| … 1M                                                             |   2.1 |      1.9 |            0.0 |      0.0 |          37 |        6 |
| FBX, 250,000 triangles                                           |   1.3 |      1.6 |            0.0 |      0.0 |          37 |        6 |
| … 1M                                                             |   2.3 |      2.9 |            0.0 |      0.1 |          37 |        6 |
| DAE, 100,000 triangles                                           |   0.9 |      1.0 |            0.0 |      0.1 |          37 |        6 |
| … 400,000                                                        |   1.5 |      1.9 |            0.0 |      0.0 |          37 |        6 |
| 3MF, 100,000 triangles                                           |   1.0 |      0.8 |            0.0 |      0.0 |          37 |        6 |
| … 400,000                                                        |   1.6 |      1.1 |            0.0 |      0.0 |          37 |        6 |
| USDA, 100,000 triangles                                          |   0.9 |      1.1 |            0.0 |      0.0 |          37 |        6 |
| … 400,000                                                        |   1.5 |      2.1 |            0.0 |      0.1 |          37 |        6 |
| 250,000 Gaussian splats                                          |   2.9 |        – |            0.1 |        – |          76 |        – |
| … 1M                                                             |   4.2 |        – |            0.1 |        – |          76 |        – |

<!-- /results -->
