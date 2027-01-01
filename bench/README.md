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

- **Very large shapes, STL and meshopt** take up to twice as long to open as with three.js, which gives
  the bytes of the file to the GPU as they are. Here they are copied into the memory of the WASM and out
  of it again, and STL is turned into a GLB in between. meshopt is unpacked without SIMD, which Safari
  has only since version 16.4.
- **USD** takes about 1.5 times as long. Most of that is the library that reads it.
- **Many kinds of material** still stop the page for about a second the first time. It waits for the GPU,
  which builds one shader for each kind.
- **Thousands of parts** each need their own calls. To draw equal ones together, or in the order of their
  materials, would change what is in front where surfaces lie in each other.

## The numbers now

<!-- results -->

Apple M1 Max, Chromium 161.0.8219.4, the median of 3 runs. The first number is miru3d, the second three.js.

**The first page**

|                              | miru3d | three.js |
| ---------------------------- | -----: | -------: |
| until the model is there, ms |    202 |      255 |
| download, gzip               | 158 KB |   180 KB |

**Opening a file**, in ms, and the memory after it

|                                                                  |  open | three.js | page stands still | three.js | memory | three.js |
| ---------------------------------------------------------------- | ----: | -------: | ----------------: | -------: | -----: | -------: |
| a shape of 2,000 triangles                                       |   8.2 |       20 |               0.0 |      0.0 |  35 MB |    37 MB |
| one shape of 1M triangles                                        |    41 |       35 |               0.0 |      0.0 |  63 MB |    65 MB |
| … 4M                                                             |   140 |       88 |               140 |       84 | 147 MB |   149 MB |
| 2,000 parts with 40 materials                                    |    79 |      112 |                79 |      109 |  48 MB |    57 MB |
| … 8,000                                                          |   288 |      402 |               288 |      398 |  86 MB |   113 MB |
| 2,000 nodes that show the same shape                             |    18 |       42 |               0.0 |      0.0 |  35 MB |    40 MB |
| … 8,000                                                          |    41 |       90 |               0.0 |       87 |  35 MB |    49 MB |
| 200 parts that name the vertices of a whole of 400,000 triangles |    51 |       35 |                51 |      0.0 |  46 MB |    49 MB |
| … 800                                                            |    67 |       50 |                67 |      0.0 |  46 MB |    51 MB |
| 10 bodies with 100 bones and 20,000 triangles each, moving       |    32 |       95 |               0.0 |       92 |  44 MB |    50 MB |
| … 40                                                             |    89 |      552 |                89 |      547 |  71 MB |    84 MB |
| a face of 40,000 triangles with 52 expressions, moving           |    26 |       61 |               0.0 |       58 |  61 MB |   104 MB |
| … 160,000                                                        |    66 |      156 |                66 |      153 | 140 MB |   278 MB |
| 12 images of 2048 × 2048                                         |    95 |      398 |               0.0 |      357 |  38 MB |    37 MB |
| 32 kinds of material                                             |   979 |    2,225 |               970 |    2,217 |  35 MB |    38 MB |
| Draco, 1M triangles in one part                                  |   343 |      267 |               0.0 |      0.0 |  36 MB |    66 MB |
| Draco, 500 parts of 1,000 triangles                              |   100 |       85 |               0.0 |      0.0 |  37 MB |    58 MB |
| … 2,000                                                          |   272 |      233 |               115 |       76 |  44 MB |   109 MB |
| meshopt, 1M triangles                                            |    91 |       48 |                91 |      0.0 |  44 MB |    65 MB |
| a .gltf with its data as base64, 1M triangles                    |   395 |      453 |               395 |      279 |  72 MB |   102 MB |
| OBJ, 250,000 triangles                                           |   474 |      347 |               0.0 |      344 |  66 MB |    61 MB |
| … 1M                                                             | 1,870 |    1,369 |                53 |    1,366 | 163 MB |   133 MB |
| STL, 250,000 triangles                                           |    69 |       42 |               0.0 |      0.0 |  56 MB |    55 MB |
| … 1M                                                             |   223 |      111 |               101 |      108 | 121 MB |   109 MB |
| PLY, 250,000 triangles                                           |    76 |       57 |               0.0 |       54 |  47 MB |    43 MB |
| … 1M                                                             |   216 |      159 |               0.0 |      157 |  84 MB |    61 MB |
| FBX, 250,000 triangles                                           |    94 |      126 |               0.0 |      123 |  50 MB |    65 MB |
| … 1M                                                             |   307 |      405 |               0.0 |      402 |  95 MB |   158 MB |
| DAE, 100,000 triangles                                           |   104 |      110 |               0.0 |      107 |  43 MB |    44 MB |
| … 400,000                                                        |   329 |      426 |               0.0 |      423 |  70 MB |    66 MB |
| 3MF, 100,000 triangles                                           |   155 |      323 |               0.0 |      320 |  38 MB |    39 MB |
| … 400,000                                                        |   511 |    1,312 |               0.0 |    1,309 |  47 MB |    44 MB |
| USDA, 100,000 triangles                                          |   190 |      118 |               0.0 |      114 |  43 MB |    44 MB |
| … 400,000                                                        |   638 |      416 |               0.0 |      412 |  67 MB |    66 MB |
| 250,000 Gaussian splats                                          |   145 |        – |               0.0 |        – |  60 MB |        – |
| … 1M                                                             |   440 |        – |                89 |        – | 135 MB |        – |

**One frame** while the camera turns or the model moves, in ms

|                                                                  | frame | three.js | of it the page | three.js | WebGL calls | three.js |
| ---------------------------------------------------------------- | ----: | -------: | -------------: | -------: | ----------: | -------: |
| a shape of 2,000 triangles                                       |   0.9 |      0.8 |            0.0 |      0.1 |          37 |        6 |
| one shape of 1M triangles                                        |   2.0 |      2.3 |            0.0 |      0.1 |          37 |        6 |
| … 4M                                                             |   3.0 |      3.7 |            0.0 |      0.1 |          37 |        6 |
| 2,000 parts with 40 materials                                    |   6.9 |      8.1 |            1.1 |      3.1 |      10,034 |    6,084 |
| … 8,000                                                          |    23 |       32 |            4.3 |       21 |      40,034 |   24,084 |
| 2,000 nodes that show the same shape                             |   3.3 |      3.8 |            0.4 |      1.5 |       4,035 |    4,004 |
| … 8,000                                                          |   6.1 |      9.8 |            1.4 |      6.3 |      16,035 |   16,004 |
| 200 parts that name the vertices of a whole of 400,000 triangles |   2.1 |      2.0 |            0.1 |      0.3 |         634 |      405 |
| … 800                                                            |   3.5 |      3.7 |            0.3 |      0.9 |       2,434 |    1,605 |
| 10 bodies with 100 bones and 20,000 triangles each, moving       |   1.5 |      1.9 |            0.4 |      0.7 |          71 |       71 |
| … 40                                                             |   4.1 |      4.6 |            1.8 |      2.0 |         161 |      281 |
| a face of 40,000 triangles with 52 expressions, moving           |   2.3 |      1.6 |            1.3 |      0.1 |          41 |        3 |
| … 160,000                                                        |   5.4 |      2.7 |            3.8 |      0.1 |          41 |        3 |
| 12 images of 2048 × 2048                                         |   0.9 |      1.1 |            0.1 |      0.1 |         106 |       40 |
| 32 kinds of material                                             |   1.3 |      1.3 |            0.1 |      0.1 |         504 |      231 |
| Draco, 1M triangles in one part                                  |   2.0 |      2.2 |            0.0 |      0.1 |          37 |        6 |
| Draco, 500 parts of 1,000 triangles                              |   3.0 |      3.5 |            0.3 |      0.8 |       1,534 |    1,504 |
| … 2,000                                                          |   7.5 |      9.8 |            0.7 |      3.7 |       6,034 |    6,004 |
| meshopt, 1M triangles                                            |   1.9 |      2.2 |            0.0 |      0.1 |          37 |        6 |
| a .gltf with its data as base64, 1M triangles                    |   1.9 |      1.0 |            0.0 |      0.0 |          37 |        6 |
| OBJ, 250,000 triangles                                           |   1.4 |      1.6 |            0.0 |      0.0 |          36 |        6 |
| … 1M                                                             |   1.6 |      2.1 |            0.0 |      0.1 |          36 |        6 |
| STL, 250,000 triangles                                           |   1.7 |      1.7 |            0.0 |      0.1 |          36 |        6 |
| … 1M                                                             |   2.0 |      2.0 |            0.0 |      0.1 |          36 |        6 |
| PLY, 250,000 triangles                                           |   1.2 |      1.1 |            0.0 |      0.0 |          36 |        6 |
| … 1M                                                             |   2.5 |      1.9 |            0.0 |      0.1 |          36 |        6 |
| FBX, 250,000 triangles                                           |   0.9 |      1.6 |            0.0 |      0.0 |          36 |        6 |
| … 1M                                                             |   2.3 |      3.3 |            0.0 |      0.1 |          36 |        6 |
| DAE, 100,000 triangles                                           |   0.7 |      1.1 |            0.0 |      0.1 |          36 |        6 |
| … 400,000                                                        |   1.5 |      2.0 |            0.0 |      0.0 |          36 |        6 |
| 3MF, 100,000 triangles                                           |   0.8 |      1.0 |            0.0 |      0.1 |          36 |        6 |
| … 400,000                                                        |   1.1 |      0.7 |            0.0 |      0.0 |          36 |        6 |
| USDA, 100,000 triangles                                          |   1.0 |      1.3 |            0.0 |      0.1 |          36 |        6 |
| … 400,000                                                        |   1.6 |      2.4 |            0.0 |      0.1 |          36 |        6 |
| 250,000 Gaussian splats                                          |   3.2 |        – |            0.1 |        – |          76 |        – |
| … 1M                                                             |   4.2 |        – |            0.1 |        – |          76 |        – |

<!-- /results -->
