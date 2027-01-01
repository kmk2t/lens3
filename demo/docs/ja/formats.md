# 開ける形式

miru3d は 25 種類のファイルを開きます。glTF はそのままで開き、ほかの形式にはそれぞれ変換の部品があります。部品は、そのファイルを初めて開くときに読み込みます。

[![](../../examples/formats/preview.webp) 動かしてみる: 同じモデルを 20 形式で](../../examples/formats/)

## 変換の部品

そのままで開けるのは glTF です。ほかの形式は、変換の部品を渡します。部品は形式ごとに別の Worker と WebAssembly で、その形式のファイルを開くまで何も読み込みません。

```js
import fbx from "miru3d/importers/fbx";
import mesh from "miru3d/importers/mesh"; // OBJ・STL・PLY

const viewer = await createViewer(canvas, { importers: [mesh, fbx] });
```

`miru3d/importers/all` は全部の一覧です。ほかの部品は `3ds`・`3mf`・`abc`・`amf`・`bvh`・`dae`・`mmd`（PMX・PMD）・`off`・`points`（PCD・XYZ）・`splat`（SPLAT・SPZ・スプラットの PLY）・`usd`・`vox`・`x3d`（VRML・X3D）です。ほとんど glTF だけを見せるページは、一覧を最初の読み込みから外せます。`importers: () => import("miru3d/importers/all").then((m) => m.default)` と書くと、変換の部品が要るモデルを初めて開くときに呼ばれます。

## 形式と部品

形式ごとに出せるものと出せないものは、[README](../../../README.ja.md#開けるもの) にあります。

### シーンとキャラクター

| 形式    | ファイル                 | import                 |
| ------- | ------------------------ | ---------------------- |
| GLB     | `.glb`                   | 要りません             |
| glTF    | `.gltf`                  | 要りません             |
| VRM     | `.vrm`                   | 要りません             |
| FBX     | `.fbx`                   | `miru3d/importers/fbx` |
| USD     | `.usd`・`.usda`・`.usdc` | `miru3d/importers/usd` |
| USDZ    | `.usdz`                  | `miru3d/importers/usd` |
| DAE     | `.dae`                   | `miru3d/importers/dae` |
| Alembic | `.abc`                   | `miru3d/importers/abc` |

### 形・3D プリント

| 形式 | ファイル                           | import                  |
| ---- | ---------------------------------- | ----------------------- |
| OBJ  | `.obj`（`.mtl` も）                | `miru3d/importers/mesh` |
| STL  | `.stl`                             | `miru3d/importers/mesh` |
| PLY  | `.ply`                             | `miru3d/importers/mesh` |
| 3MF  | `.3mf`                             | `miru3d/importers/3mf`  |
| 3DS  | `.3ds`                             | `miru3d/importers/3ds`  |
| OFF  | `.off`                             | `miru3d/importers/off`  |
| AMF  | `.amf`                             | `miru3d/importers/amf`  |
| VRML | `.wrl`・`.wrz`・`.vrml`            | `miru3d/importers/x3d`  |
| X3D  | `.x3d`・`.x3dv`・`.x3dz`・`.x3dvz` | `miru3d/importers/x3d`  |

### スプラット・点群・ボクセル・動き

| 形式  | ファイル                         | import                    |
| ----- | -------------------------------- | ------------------------- |
| SPLAT | `.splat` と、スプラットの `.ply` | `miru3d/importers/splat`  |
| SPZ   | `.spz`                           | `miru3d/importers/splat`  |
| PCD   | `.pcd`                           | `miru3d/importers/points` |
| XYZ   | `.xyz`                           | `miru3d/importers/points` |
| VOX   | `.vox`                           | `miru3d/importers/vox`    |
| BVH   | `.bvh`                           | `miru3d/importers/bvh`    |
| PMX   | `.pmx`                           | `miru3d/importers/mmd`    |
| PMD   | `.pmd`                           | `miru3d/importers/mmd`    |

## Gaussian splat

スプラットは光も含めて記録したものなので、光・影・まわりの部屋・トーンマッピングでは変わりません。[動くところを見る](../../examples/splats/)。
