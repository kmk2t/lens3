# lens3

Mac とブラウザで動く、小さな 3D モデルのビューア。ファイルを開いて全部の向きから見て、ゲームに入れる前に、大きさ・三角形の数・骨・動き・テクスチャを確かめられます。

[English](README.md)

- **すぐ開く。** 描画は Rust を WebAssembly にしたもので、WebGL2 で描きます。
- **小さい。** Mac アプリは macOS の WebView を使い、ブラウザを同梱しません。GLB を表示するコードは gzip で 170 KB 未満です。
- **ファイルを外に送らない。** ページが自分でファイルを開き、どのサーバーとも通信しません。
- **ほかの部品は要るときだけ読む。** Draco・KTX2・FBX・USD・DAE・3MF・BVH・VOX・3DS・MMD・点群（PCD・XYZ）・OFF・AMF・VRML と X3D・Alembic・Gaussian splat・CAD の各形式の部品と、OBJ・STL・PLY をまとめた部品は、そのファイルを開いたときだけ読み込みます。

## 開けるもの

| 形式            | 表示するもの                                                                                                         | 単位と向き                                       |
| --------------- | -------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------ |
| GLB・glTF・VRM  | 下のとおり。VRM は中身の glTF として表示します                                                                       | メートル                                         |
| FBX             | 骨・モーフ・動き・色・画像（埋め込みも）                                                                             | ファイルの単位と向きを、メートルと Y 上に直す    |
| USD・USDZ       | 骨・モーフ・動き・材質・画像・ほかの USD の参照                                                                      | ファイルの単位と向きを、メートルと Y 上に直す    |
| DAE             | 骨・モーフ・動き・色・画像                                                                                           | ファイルの単位と向きを、メートルと Y 上に直す    |
| 3MF             | 部品を組み立てた形と、色・画像                                                                                       | メートルに直し、Z 上を Y 上に直す                |
| CAD             | 次の表のとおり                                                                                                       | メートルに直し、Z 上を Y 上に直す                |
| BVH             | 骨を線で出し、動かします                                                                                             | 単位なし。Y 上                                   |
| VOX             | MagicaVoxel の場面。並べたモデルと、金属・ガラス・光る色                                                             | 単位なし（ボクセル 1 個が 1）。Z 上を Y 上に直す |
| 3DS             | 形と、色・画像・なめらかさのグループ                                                                                 | 単位なし。Z 上を Y 上に直す                      |
| PMX・PMD（MMD） | 体の形と、色・画像・骨                                                                                               | 単位なし。Y 上で、正面を向きます                 |
| BLEND           | Mac アプリで、Blender が入っているときだけ                                                                           | メートルに直し、Z 上を Y 上に直す                |
| PCD・XYZ        | 色の付いた点。法線があれば陰も付きます                                                                               | 単位なし。Z 上を Y 上に直す                      |
| PLY・SPLAT・SPZ | Gaussian splat。見る向きで変わる色も出します。GLB に入ったものも開きます                                             | 単位なし。PLY と SPLAT は Y 上に直す             |
| OFF             | 色の付いた面か点                                                                                                     | 単位なし。数字のまま Y 上で表示                  |
| AMF             | 並べた物と、その色。圧縮したものも開きます                                                                           | メートルに直し、Z 上を Y 上に直す                |
| VRML・X3D       | どの書き方でも（圧縮したものも）開き、形・画像・肌のついた体と、時計で回る・動く・大きさが変わるものを出します。Y 上 | メートル。VRML は 2.0（97）                      |
| Alembic         | 最初の時点の形と、頂点の色                                                                                           | 数字のまま、Y 上                                 |
| OBJ             | MTL と画像も読みます                                                                                                 | 単位が無いので、大きさも単位なし。Y 上           |
| STL             | テキストとバイナリ                                                                                                   | 単位なし。多くのソフトに合わせて Z 上            |
| PLY             | 面か点、テキストとバイナリ、頂点の色、画像 1 枚                                                                      | 単位なし。数字のまま Y 上で表示                  |

画像は PNG・JPEG・WebP・KTX2・AVIF・GIF・BMP・TGA を表示します。DDS と PSD は表示できません。

BLEND の中身を全部読めるのは Blender だけです。そのため Mac アプリは、その Mac の Blender を裏で動かし、GLB に書き出させて表示します。ファイルの中のスクリプトは動かしません。元のファイルと Blender の設定は変えません。Blender で開いたときと同じように、ファイルが指す画像や部品は、この Mac のどこにあっても使います。ファイルのフォルダの外から使ったものは、保存にも入るので、欄に名前を出します。ブラウザで開いたときと、Blender が入っていないときは、書き出し方を案内します。

Blender を動かす前に、Blender Foundation の署名があるかを確かめます。自分で組み立てた Blender など、署名の無いものは、場所を見せて使うかを聞きます（アプリを終えるまでに 1 回）。大きなファイルは時間がかかるので、時間の上限はありません。「やめる」を押すと Blender も終わります。

CAD のファイルに入っているのは式で書いた面なので、三角形に直して表示します。小さいモデルは細かく、面が何千もあるモデルは粗くします。部品は組み立てた位置に置き、立体と面の色も出します。

| ソフト               | ファイル                  | 確かめたもの                                                                       |
| -------------------- | ------------------------- | ---------------------------------------------------------------------------------- |
| 共通（STEP）         | `.step`・`.stp`           | 色の付いた組み立て                                                                 |
| 共通（IGES）         | `.iges`・`.igs`           | 色の付いた立体 3 つの部品                                                          |
| Rhino                | `.3dm`                    | 色の付いた立体 3 つの部品（Rhino 以外で作ったもの）                                |
| FreeCAD              | `.FCStd`                  | 色の付いた組み立て（FreeCAD 以外で作ったもの）                                     |
| Open CASCADE（BREP） | `.brep`・`.brp`           | 立体 1 つ。ファイルに色は入りません                                                |
| SolidWorks           | `.sldprt`・`.sldasm`      | 色の付いた立体 3 つの部品（SolidWorks 以外で作ったもの）                           |
| Fusion               | `.f3d`・`.f3z`            | 色の付いた立体 3 つの部品（Fusion 以外で作ったもの）                               |
| NX                   | `.prt`                    | 色の付いた立体 3 つの部品（NX 以外で作ったもの）                                   |
| Solid Edge           | `.par`・`.psm`・`.asm`    | 立体 3 つの部品（Solid Edge 以外で作ったもの）。色は出ません                       |
| Inventor             | `.ipt`・`.iam`            | 実物では未確認（壊れたファイルだけ）。開けないことがあります                       |
| CATIA V5             | `.CATPart`・`.CATProduct` | 実物では未確認（壊れたファイルだけ）。開けないことがあります                       |
| Creo                 | `.prt`・`.asm`            | 実物では未確認（壊れたファイルだけ）。多くの面が欠けることがあります               |
| SketchUp             | `.skp`                    | 開けません。使っている cadmpeg が形を読めないため。GLB か DAE で書き出してください |

出ないもの:

- **VRM:** トゥーンの見た目、表情、揺れものの動き
- **FBX:** ライト、曲線と曲面、コンストレイント、キャッシュ、遠くで使う簡単な形（LOD）、モーフの途中の形、1 つの部品の 2 組目の骨、重ねたテクスチャ、凹凸・金属・粗さ・陰・透明度の画像。頂点は、重みの強い順に 4 本の骨で動きます
- **USD**（USDA・USDC・USDZ も）**:** ライト、曲線と曲面、コマごとに頂点を持つメッシュ、モーフの途中の形、金属と粗さが別々の画像。細かく分けて丸める面は、粗い形のまま陰だけ滑らかにします。頂点は、重みの強い順に 4 本の骨で動きます
- **DAE:** ライト、曲線と曲面、コンストレイント、物理、穴の開いた多角形。頂点は、重みの強い順に 4 本の骨で動きます
- **3MF:** いくつかの材質を混ぜたもの。スライスやラティスの拡張が必須のファイルは開けません
- **CAD:** スケッチ、寸法、曲線だけのもの、非表示の部品、表面の画像、Solid Edge の色、部品を作った手順。読めない面があるときは、情報の欄にその数を出します。SolidWorks・Fusion・NX・Solid Edge・Inventor・CATIA・Creo の形式は公開されていないので、一部が欠けることがあります。同じソフトから STEP で書き出すほうが確実です。組み立てのファイルは、部品のファイルと一緒に置いてください
- **BVH:** ファイルにあるのは骨だけで、体はありません
- **VOX:** 動き（最初の状態を表示します）、非表示のモデルとレイヤー、雲、2018 年より前のファイルの材質。光る色は明るく出ますが、まわりは照らしません
- **3DS:** 動き、ライト、カメラ、同じ形を何か所にも置いたもの、凹凸・不透明度・2 枚目の画像
- **PMX・PMD:** 動き（VMD ファイル）、表情、物理、輪郭線、影と映り込みの画像。画像の半透明は、出すか抜くかのどちらかになります
- **BLEND:** Blender が GLB に書き出さないもの。ライト、非表示のもの、毛、煙や雲、画像と決まった値だけでは作れない材質です。ジオメトリノードで並べたものも、全部で 1,000 万面を超えると出ません。シェイプキーのあるメッシュは、モディファイアーのうちアーマチュアだけが効きます。スクリプトを使うドライバーは動きません
- **PCD・XYZ:** 反射の強さなど、位置・色・法線のほかの数。測量のように原点から遠いモデルは、原点の近くに動かします。XYZ には何の数かが書かれていないので、色と法線は数の大きさから見分けます
- **OFF:** バイナリのものと、4 次元以上の形は開けません
- **AMF:** 画像、式で決める色、材質を混ぜたもの。曲がった三角形は平らに出します
- **VRML・X3D:** VRML 1.0、ファイルが自分で作ったノード（`PROTO`）、別ファイルの取り込み（`Inline`）、文字、平らな図形、NURBS、数字で書いた画像（`PixelTexture`）、回転・移動・拡大のほかの動き、スクリプト、ライト、視点
- **Alembic:** 動きのすべて、点から点へまっすぐでない曲線、古い種類（HDF5）のファイル。材質と画像は形式に無いので、ほとんどのモデルは灰色です
- **OBJ:** 線・単独の点・曲線、凹凸・金属・粗さ・透明度の画像
- **STL:** 一部のソフトが入れる色
- **PLY:** 辺、面ごとの色、2 枚以上の画像
- **Gaussian splat:** SPZ の色の 4 次の成分、GLB の中で圧縮したもの、SOG や KSPLAT などほかの形式。スプラットの色だけがあって大きさの無い PLY は、点として表示します。ほとんどのスプラットから遠く離れたものが少しだけあるときは、欄の大きさと最初の向きの計算から外します。1,000 万個を超えるものは開けません

glTF の中身:

- PNG・JPEG・WebP・KTX2 のテクスチャ、Draco と Meshopt の圧縮、量子化と sparse のデータ
- 骨、モーフ、動き（LINEAR・STEP・CUBICSPLINE）
- metallic-roughness・unlit・古い specular-glossiness の材質
- 車の塗装のようなクリアコート（`KHR_materials_clearcoat`）と、その絵と専用の法線の絵
- ガラス（`KHR_materials_transmission`）と、その厚みと色（`KHR_materials_volume`）、屈折率（`KHR_materials_ior`）、強さと厚みの絵。ガラス越しに、別のガラス・半透明の面・Gaussian splat は見えません
- Gaussian splat（`KHR_gaussian_splatting`）。ほかの形と一緒でも表示します

Mac アプリとブラウザの画面は、どのモデルもビューアの[組み込みの部屋](#ページにビューアを入れる)で照らすので、金属には部屋の壁と明かりが映ります。影は出ません。自分のページに入れたビューアでは、影を出せて、自分で作った部屋や景色の画像も映せます。どちらも、金属・ガラス・クリアコートにまわりの形は映りません。ファイルの中に表示できないものがあるときは、情報の欄に名前を出します。3ds Max・Maya・Cinema 4D・SketchUp・IFC のファイルを開くと、lens3 で開ける形式への書き出し方を案内します。

## 使う

Xcode のコマンドラインツールの入った Mac と [mise](https://mise.jdx.dev) が要ります。残り（Rust・Bun・Node・Binaryen）は mise が、いつもの置き場所に入れます。ほかのプロジェクトからも同じものが見えます。

```sh
mise install
mise exec -- bun install
mise exec -- bun run app      # target/lens3.app を作る
mise exec -- bun run models   # .artifacts/models に見本のモデルを作る

open -a "$PWD/target/lens3.app" .artifacts/models/crate/crate.obj
```

ファイルやフォルダを窓に落とす、⌘O で選ぶ、Finder の「このアプリケーションで開く」から開くこともできます。既定のアプリは変えません（VRM のようにほかに開けるアプリが無い形式だけは、macOS が lens3 を選びます）。アプリは約 90 MB です（CAD の読み取り部品を圧縮して持ち、開くファイルに要る 1 個だけを解きます）。署名は、組み立てた Mac の中だけで使えるものです。

開いているファイルに同じ名前で書き出すと、Mac アプリは向き・動き・再生の位置を保ったまま新しい版に替えます。

ブラウザで使うときは、`mise exec -- bun run wasm` を 1 回実行してから `mise exec -- bun run dev`。`.gltf` や OBJ はほかのファイルも要ることが多いので、まとめて落とすか、フォルダごと落としてください。足りないファイルがあるときは、出せるところまで表示して名前を並べます。あとから足せます。モデルが書いている場所に無いファイルは名前で探し、見つけたことを欄に出します。手元にモデルが無いときは、最初の画面の「見本を開く」で、ページに入っている小さな椅子を開けます。

| すること       | マウス                           | タッチ     | キー（モデルを選んでいるとき） |
| -------------- | -------------------------------- | ---------- | ------------------------------ |
| 回す           | ドラッグ                         | 1 本指     | 矢印                           |
| 近づく         | ホイール、トラックパッドのピンチ | ピンチ     | `+` と `-`                     |
| 横にずらす     | 右ボタンでドラッグ               | 2 本指     | Shift と矢印                   |
| 全体を表示する | 「全体を表示」のボタン           | 同じボタン | `F`                            |
| 再生・停止     | 左下のボタン                     | 同じボタン | スペース                       |

## モデルを直す

「編集」を押すと、欄が編集に替わります。部品を押して直し、全体を新しい GLB として保存します。開いたファイルは変わりません。

- 部品・まとまり・モデル全体を、つまみか数字で**動かす・回す・大きさを変える**
- **床に置く**、90° 回す、大きさを数字で決める（横倒しの STL は、これで直せます）
- 部品を**消す**、**色・金属・ざらつき・不透明度**を変える

| すること             | マウスとキー                                             | タッチ                                   |
| -------------------- | -------------------------------------------------------- | ---------------------------------------- |
| 部品を選ぶ           | クリック、または「部品」の一覧から                       | タップ、「部品」                         |
| 足して選ぶ・外す     | Shift を押しながらクリック、または「部品」の「複数選ぶ」 | 「複数選ぶ」                             |
| まとまりを選ぶ       | 欄の上にある名前を押す                                   | 同じ                                     |
| モデル全体に戻る     | モデルの外をクリック、または Escape                      | モデルの外をタップ、または「モデル全体」 |
| 動かす・回す・大きさ | 矢印・弧・四角を引く、または数字を書く                   | 同じ（「数値」）                         |
| 15° ずつ回す         | Shift を押しながら引く                                   | –                                        |
| 消す                 | Delete か Backspace、名前の横の「削除」                  | 「削除」                                 |
| 元に戻す・やり直す   | ⌘Z・⇧⌘Z（Mac のほかは Ctrl。Ctrl+Y でもやり直す）        | 上の列の矢印                             |
| 保存する             | ⌘S（Ctrl+S）                                             | 「GLB で保存」                           |

点や面を 1 つずつ直す、部品を足す・複製する、縦・横・奥行の 1 つだけを伸ばす、動きや画像を直すことはできません。Gaussian splat は編集できません。

保存で残るもの:

- **GLB・glTF・VRM を開いたとき:** 直していないものは、lens3 が表示しないものも含めて全部残ります。画像と動きもそのままです。VRM は VRM のまま保存します。別の場所で名前だけで見つけた画像のうち、モデルのどこでも使っていないものだけは、GLB に入れません。
- **ほかの形式を開いたとき:** lens3 が表示しているものが残ります。ライトや、CAD の寸法と作った手順など、GLB に入らないものは欄に名前を出します。
- もとのファイルの中の作者名・パスなども、そのまま残ります。人に渡す前に確かめてください。
- GLB の単位はメートルです。STL のように単位の無い形式では、もとの数字の単位を 1 回だけ聞きます。

## ページにビューアを入れる

ビューアは、パッケージ `lens3` として、アプリなしで使えます。npm にはまだありません（最初の版の準備中です）。それまでは、`mise exec -- bun run package` でパッケージ（`.artifacts` の中の `.tgz`）を作れます。`npm install <ファイル>` でプロジェクトに入ります。CAD 以外の全部が入っています。CAD を入れると約 50 倍の大きさになるためです。バージョンごとの変更は [CHANGELOG.md](CHANGELOG.md)（英語）にあります。

```js
import { createViewer } from "lens3";

const viewer = await createViewer(document.querySelector("canvas"));
const info = await viewer.load("model.glb");
console.log(info.triangles, viewer.animations);
```

そのままで開けるのは glTF です。ほかの形式は、変換の部品を渡します。部品は形式ごとに別の Worker と WebAssembly で、その形式のファイルを開くまで何も読み込みません。

```js
import fbx from "lens3/importers/fbx";
import mesh from "lens3/importers/mesh"; // OBJ・STL・PLY

const viewer = await createViewer(canvas, { importers: [mesh, fbx] });
```

`lens3/importers/all` は全部の一覧です。ほかの部品は `3dm`・`3ds`・`3mf`・`abc`・`amf`・`bvh`・`catia`・`creo`・`dae`・`freecad`（FCStd・BREP）・`fusion`・`iges`・`inventor`・`mmd`（PMX・PMD）・`nx`・`off`・`points`（PCD・XYZ）・`solidedge`・`solidworks`・`splat`（SPLAT・SPZ・スプラットの PLY）・`step`・`usd`・`vox`・`x3d`（VRML・X3D）です。ほとんど glTF だけを見せるページは、一覧を最初の読み込みから外せます。`importers: () => import("lens3/importers/all").then((m) => m.default)` と書くと、変換の部品が要るモデルを初めて開くときに呼ばれます。パッケージには `3dm`・`catia`・`creo`・`freecad`・`fusion`・`iges`・`inventor`・`nx`・`solidedge`・`solidworks`・`step` が無く、`all` は残りの一覧です。

ふつうの GLB と glTF だけを見せるページは、ビューアを `lens3/glb` から読み込めます。使い方は同じで、Draco と KTX2 の展開の部品と Gaussian splat だけがありません。組み立ての道具が、これらのファイル（700 KB 以上）をページと一緒に出力しなくなります。

```js
import { createViewer } from "lens3/glb";
```

これらが要るモデルを `lens3/glb` で開くと、コードが `part` の `ViewerError` になります。`lens3` では、要るモデルを開いたときにだけ読み込みます。

`load` には、URL、ファイルの中身、または使う人が選んだ・落としたファイルを渡します。ファイルがいくつかあるときは、その中のモデルを開き、ほかのファイルはモデルが書いている名前で探します。

```js
import { filesFromDrop, modelFiles, withFiles } from "lens3";

input.onchange = () => input.files.length && viewer.load(input.files);
canvas.ondrop = async (e) => {
  e.preventDefault();
  // フォルダも受け取る（`e.dataTransfer.files` には入らない）
  const model = modelFiles(await filesFromDrop(e.dataTransfer));
  const info = await viewer.load(model);
  // info.missing は、モデルが要るのに見つからなかったファイルの名前。ファイルを足して探すとき:
  // viewer.load(withFiles(model, moreFiles))
};
// 中身だけを渡すと名前が無い。名前でしか見分けられない形式があるので、名前を添える
await viewer.load(bytes, { name: "scan.xyz" });
```

モデルは、隣のファイルのほかに、`../` で同じサーバーの別の道も指せます。それが自分のページと同じサーバーなら、ブラウザは cookie を付けて読みに行きます。そこに置いた他人のモデルを開くときは、気を付けてください。ほかのサーバーのファイルは読みません。モデルが指すファイルの読み込みをサーバーが転送したときは断り、`info.missing` と `info.redirected` に名前を入れます。モデル本体の転送には従います。

`info.elsewhere` は、モデルが書いている場所に無く、名前だけで見つけたファイルです。1 つのモデルで探す名前は 10,000 個まで、読む量は約 4 GB までです（別の名前で同じ中身がまた来た分は 512 MB まで）。残りは見つからなかったものとして扱います。

失敗には種類のコードが付くので、ページの言葉で伝えられます。

```js
import { ViewerError } from "lens3";

try {
  const info = await viewer.load(url, { signal });
  status.textContent = info.missing.length ? `見つからない: ${info.missing.join(", ")}` : "";
} catch (e) {
  // signal で止めた、または先に別のモデルを開いた
  if (signal.aborted || e.name === "AbortError") return;
  if (!(e instanceof ViewerError)) throw e;
  // truncated, format, version, broken, empty, too-large, missing, part, read, gpu, crashed
  status.textContent = e.code === "missing" ? `${e.files.join(", ")} が要ります` : sentences[e.code];
}
```

表示できなかったときは、前のモデルがそのまま残ります。`viewer.dispose()` でメモリと GPU を返します。

最初の見え方と、操作でどこまで回せるかは、ページが決められます。

```js
const home = { yaw: -0.5, pitch: 0.25 };
const viewer = await createViewer(canvas, {
  camera: home,
  controls: {
    yaw: [-1.2, 1.2],
    pitch: [0, 1.35],
    keys: {
      ArrowLeft: (viewer) => viewer.rotate(0.1, 0), // 逆向きに回す
      ArrowRight: (viewer) => viewer.rotate(-0.1, 0),
      r: (viewer) => viewer.setCamera(home),
      " ": false, // Space はページに任せる
    },
  },
});
// このモデルだけ、場所をそのまま指定する
const camera = { eye: [0, 1, 4], target: [0, 0.5, 0], fov: 24, near: 0.1, far: 80 };
await viewer.load("model.glb", { camera });
```

`camera` は最初のコマから効きます。モデルの画像を読んでいる間も同じです。渡すのは、`viewer.camera` と同じ形の場所そのものか、モデル全体が入る距離から見る向きです。`yaw` は 0 が +Z（glTF の正面）から、`pitch` は 0 が水平で、どちらもラジアンです。`createViewer` に渡したものは、`load` に `camera` を渡さなかったすべてのモデルに使います（`keep: true` なら、今の見え方のままです）。どちらにも渡さなければ、`load` が向きを選び、モデル全体が入るようにします。

`controls` は、マウス・タッチ・キーの操作です。`false` で無しになり、オブジェクトで一部を変えられます。`yaw` と `pitch` はカメラを回せる範囲で、`viewer.rotate` もこれを守ります。`keys` はイベントの `key` の名前で書き、`false` にしたキーはページに任せます。最初は、矢印で回す、Shift と矢印で動かす、`+` と `-` で拡大と縮小、`f` で全体を表示、Space で再生と停止です。

モデルの見せ方を自分で決めているアプリは、残りも指定できます。

```js
const viewer = await createViewer(canvas, {
  controls: {
    zoom: [0.5, 2], // 半分の距離から 2 倍の距離まで
    pan: false, // モデルはいつも真ん中
    drag: [0.009, 0.007], // 1 ピクセルで回すラジアン。横と縦
  },
});
// 最初のコマから、画像が全部あり、動きは終わりの形
await viewer.load("model.glb", { waitForImages: true, autoplay: false, time: 0.9 });
```

`zoom` は、`load`・`setCamera`・`fit` が最後にカメラを置いた距離から数えます。マウス・タッチ・キーと `viewer.zoom` の全部が守ります。`pan: false` にすると、そのどれでも、`viewer.pan` でも、カメラは横に動きません。`drag` はマウスと 1 本指の速さで、書かなければ 0.008 です。

`waitForImages` が無ければ、先に形が出て、画像は展開できたものから出ます。付けると、全部そろうまで前のモデルが残ります。その間は、展開した画像を全部同時に持つので、メモリを多く使います。

光と影は、ページが決めます。何も書かなければ、白い空、暖かい色の地面、太陽 1 つで、影はありません。

```js
const viewer = await createViewer(canvas, {
  lights: {
    sky: { color: 0xffffff, intensity: 1 },
    ground: { color: 0xd8cfc0, intensity: 0.5 },
    suns: [
      { color: 0xfff6ea, intensity: 1.7, from: [-1, 6.6, 1.7] }, // 影を落とす光
      { intensity: 0.9, from: [-2.5, 2.6, 5] },
    ],
  },
  shadows: { blur: 0.02, floor: { y: 0, opacity: 0.13 } },
});
// 影を描けない GPU もある。そのときも、モデルは影なしで出る
if (!viewer.castsShadows) canvas.classList.add("flat");
// あとからも変えられる。書かなかったものは最初の値になる。引数なしの setShadows は影を消す
viewer.setLights({ sky: { intensity: 0.4 } });
viewer.setShadows();
```

数値は three.js と同じです。`sky` と `ground` は `HemisphereLight` の 2 つの色で、強さは別々に書きます。太陽は `DirectionalLight` で、`position` を `from` に書きます。太陽は 4 つまでで、影を落とすのは 1 つ目です。影は、モデル自身と、影だけが見える床に落ちます（`floor: false` で床なし）。`strength` は影が太陽の光をどれだけ奪うか、`blur` はやわらかい縁の幅（モデルの大きさに対する割合）です。点・線・Gaussian splat と、alpha で半分より透けた面は影を落とさず、splat の上にも影は出ません。ガラス（`KHR_materials_transmission`）は、ほかの形と同じ濃さの影を落とします。影を描き直すのは、カメラ以外のものが動いたときだけです。

空と地面だけでは、金属に映るものがほとんどありません。`environment` を書くと、モデルのまわりに、1 色の壁と光るパネルの部屋を置きます。部屋はモデルを全部の向きからやわらかく照らし、モデルに映り込みます。部屋そのものは見えません。

```js
const viewer = await createViewer(canvas, { environment: {} });
// あとからも変えられる。自分の部屋も作れる
viewer.setEnvironment({
  color: 0x9a9a98,
  panels: [
    { at: [0, 6, 0], size: [6, 6], intensity: 3 },
    { at: [-6, 2, 3], size: [2, 5], color: 0xffe2c0, intensity: 2 },
  ],
  intensity: 0.9,
});
// 引数なしなら、最初と同じで部屋なし
viewer.setEnvironment();
```

`{}` は、たいていのモデルに合う部屋です。部屋の光は空と地面の代わりになり、空と地面は `lights` に書いたときだけ足されます。足した空と地面は金属には映らず、金属に映るのは部屋だけです。太陽はそのままです。パネルは 8 枚までで、どれも [0, 0, 0] を向きます。`at` は真ん中の位置、`size` は幅と高さです。部屋は遠くにあるものとして扱うので、モデルのどこから見ても同じに映り、金属にモデル自身は映らず、部屋の光は影を落としません。`intensity` は three.js の `environmentIntensity` です。部屋を描けない GPU では、空と地面の光で表示します。

部屋の代わりに、ページが持つ画像も置けます。まわり全体を写した Radiance 形式のファイル（`.hdr`。圧縮あり・なし）で、three.js の正距円筒（equirectangular）のテクスチャと同じ向きに貼ります。lens3 は画像を 1 枚も同梱しません。画像を読む部品は、画像を渡したときだけ読み込みます。

```js
// URL・Blob・ファイルの中身
await viewer.setEnvironment({ image: "studio.hdr", intensity: 0.8 });
```

このとき `color` と `panels` は使いません。画像は promise が解決した時点で置かれます。その前にもう一度 `setEnvironment` を呼ぶと、あとの呼び出しが残り、前の promise は何もせず解決します（失敗にする `load` とは違います）。読めない画像では、`setEnvironment` が理由の分かる `ViewerError` で失敗し、前の光が残ります。`createViewer` の指定に書いた画像が読めないときは、`createViewer` が同じように失敗します。画像が読めなくてもモデルを表示したいページは、あとから `setEnvironment` で渡してください。`new Viewer` は画像を待ちません。画像なしで始め、読めた時点で置き、読めなければ `error` イベントで知らせます。画像の大きさは 8192 × 4096 画素までで、幅と高さは GPU が扱える最大のテクスチャを超えられません。

白より明るいところは切り捨てるので、日なたの白い面は濃淡が消えます。three.js と同じ明るさの圧縮（tone mapping）で、濃淡を戻せます。

```js
const viewer = await createViewer(canvas, { toneMapping: { type: "neutral", exposure: 1.08 } });
// あとからも変えられる。引数なしなら、最初と同じで圧縮なし
viewer.setToneMapping({ type: "linear", exposure: 1.5 });
```

`neutral` は three.js の `NeutralToneMapping` で、ほとんどの色をそのまま残します。`linear` は `LinearToneMapping` で、露出だけを掛けます。`exposure` は `toneMappingExposure` で、書かなければ 1 です。光を受けない材質も含めて、材質のあるもの全部に掛かります。背景・格子・床の影・Gaussian splat は変わりません。

どのオプションも、細かいことは型に書いてあります。

Content Security Policy のあるページでは、WebAssembly、Worker、`.wasm` とモデルの読み込みを許します。

```
script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; connect-src 'self'
```

`'wasm-unsafe-eval'` は、JavaScript の `eval` を許しません。`worker-src` が無ければ、スクリプトの決まりが使われます。モデルを別のサーバーから読むならそのサーバーを、`blob:` の URL から読むなら `blob:` を、`connect-src` に足します。

Electron のアプリなど、独自のプロトコルを使うときは、`fetch` で使えるようにし、`.wasm` を `application/wasm` で返します。

```js
protocol.registerSchemesAsPrivileged([
  { scheme: "app", privileges: { standard: true, secure: true, supportFetchAPI: true } },
]);
```

パッケージの `NOTICE` には、ほかの人のコードのライセンスが入っています。アプリを配るときに、`LICENSE` と一緒に入れてください。

`lens3/edit` は、ビューアが表示しているモデルを直します。ビューアと同じで、ボタンは付いていません。次の例では、クリックした部品が 90° 回ります。

```js
import { createViewer } from "lens3";
import { startEditor } from "lens3/edit";

const canvas = document.querySelector("canvas");
const viewer = await createViewer(canvas);
await viewer.load("model.glb");
const editor = await startEditor(viewer);
canvas.onclick = (e) => {
  editor.select(editor.pick(e.offsetX, e.offsetY));
  editor.move({ at: editor.middle, axis: [0, 1, 0], angle: Math.PI / 2 });
};
document.querySelector("#undo").onclick = () => editor.undo();
document.querySelector("#save").onclick = () => {
  const glb = editor.toGlb();
  document.querySelector("a[download]").href = URL.createObjectURL(glb);
  // Once it is written where it belongs: `editor.unsaved` is false until the next edit.
  editor.markSaved(glb);
};
```

`markSaved` は、受け取った GLB を書き込めたあとに呼びます。次に直すまで `editor.unsaved` は false です。`select` には、部品 1 つ、いくつかの部品、またはモデル全体を表す「なし」を渡します。ほかに `parts`・`toggle`・`remove`・`paint`、引いている間に使う `preview`、知らせの `change` があります。`leftOut` は、`info.elsewhere` のうち、どこでも使っていないので `toGlb` が保存しない画像の名前です。GLB はメートルです。単位の無いモデルは、`toGlb({ metersPerUnit: 0.001 })` で「数値はミリメートル」と伝えます。できないことは、コードの付いた `EditError` で分かります（`no-model`・`splats`・`read`・`broken`・`no-parts`・`too-large`）。1 つの編集は 1 つのモデルだけのものです。別のモデルを表示したあと、次の `startEditor`、`editor.dispose()`（開いたときの姿に戻します）のあとは `closed` になります。

## Rust から使う

クレートは crates.io にはまだありません。`importers` のクレートは、それぞれの形式を GLB に変えます。ブラウザも窓も要りません。

```rust
use lens3_import_mesh::{Code, convert_file};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    match convert_file("models/crate.obj") {
        // モデルの隣に書く。モデルに入っていない画像は、そこからのパスで書かれている
        Ok(done) => std::fs::write("models/crate.glb", done.glb)?,
        Err(e) if e.code == Code::TooLarge => eprintln!("too large"),
        Err(e) => return Err(e.into()),
    }
    Ok(())
}
```

`convert_file` は、モデルと、モデルが名前を書いているファイル（OBJ の MTL など）を読みます。読むのはモデルのフォルダの下だけです。モデル自身は、ほかの場所へのリンクでもかまいません。パイプやデバイスは読みません。`convert_with(name, read)` は、ほかの場所にあるファイルで同じことをします（名前ごとに `read` を呼びます）。`Converted` からは、形式、数値に単位があるか、GLB に入らなかったものも分かります。`wasm32` 以外に向けて組み立てるとき、変換の部品は `wasm-bindgen` に依存しません。

### 他人のファイルを扱う

`convert_file` は、ファイルが求めるだけのメモリを使います。小さなファイルでも、数 GB を使わせることができます。受け取ったファイルなど、自分で作っていないものには上限を付けてください。

```rust
use lens3_import_mesh::{Limits, convert_file_within};

let mut limits = Limits::untrusted(); // 256 ファイル、128 MiB、展開後 256 MiB、メモリはおよそ 1 GiB
limits.files = 20;
let done = convert_file_within("upload-1/crate.obj", &limits)?;
```

上限を超えるものは、メモリを取る前に `Code::TooLarge` で失敗します。`convert_within(name, &limits, open)` は、上限の付いた `convert_with` です。`open` は `File` など、`Read` のものを返します。上限だけでは足りません。次も守ってください。

- 1 件ごとに別のフォルダに置き、変換の間は中身を変えない。モデルは、自分のフォルダとその下をすべて読めます。`Limits::untrusted()` では、モデル自身がフォルダの外へのリンクのときも失敗します（`limits.links`）。
- 別のプロセスで変換し、そのプロセスのメモリにも上限を付ける。ここの上限は、ファイルの中身から見積もったもので、測ったものではありません。プロセスが落ちても、失うのはそのファイルだけです。
- 時間がかかりすぎたら、そのプロセスを終わらせる。ここでは時間を見ていません。
- `panic = "abort"` で組み立てない。変換の部品の中の panic は、ふつうは `Code::Broken` の失敗になりますが、`abort` ではプロセスごと終わります。

### 描く

`lens3-core` は glTF を読み、[glow](https://crates.io/crates/glow) で描きます。`gltf::Loader` がファイルから `Scene` を作り、`Viewer` が描きます。失敗の `Error` の `code` は `lens3_core::codes` のどれかです。ブラウザでの使い方は `crates/web` にあります。

## 構成

| フォルダ                                                            | 中身                                                                          |
| ------------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| `crates/core`                                                       | glTF を読んで描く。ブラウザのことも Mac のことも知らない                      |
| `crates/web`                                                        | `core` と JavaScript の境目                                                   |
| `crates/draco`                                                      | Draco を展開する部品。別の WebAssembly                                        |
| `packages/viewer`                                                   | canvas に付けるビューア。操作・ファイル・画像・GPU の復帰                     |
| `packages/app`                                                      | 画面。ブラウザと Mac アプリで同じもの                                         |
| `apps/desktop`                                                      | Mac アプリ。`WKWebView` の入った窓。BLEND では Blender を動かします           |
| `crates/glb-writer`                                                 | GLB を書く。変換の部品に共通のものもここ                                      |
| `importers/mesh`                                                    | OBJ・STL・PLY を GLB に変える                                                 |
| `importers/splat`                                                   | スプラットの PLY・SPLAT・SPZ を GLB に変える                                  |
| `importers/fbx`                                                     | FBX を GLB に変える（[ufbx](https://github.com/ufbx/ufbx)）                   |
| `importers/usd`・`dae`・`3mf`                                       | USD・DAE・3MF を GLB に変える（[baozi](https://crates.io/crates/baozi-core)） |
| `crates/uri`                                                        | モデルの中の URI を読む                                                       |
| `crates/scene-writer`                                               | その 3 つに共通の、baozi のシーンを GLB に変える部分                          |
| `crates/packed-text`                                                | 圧縮したテキストと XML を読む                                                 |
| `crates/splats`                                                     | スプラットを GPU 用に詰める。`core` と `importers/splat` が使う               |
| `importers/bvh`                                                     | BVH を GLB に変える                                                           |
| `importers/vox`・`3ds`・`mmd`・`points`・`off`・`amf`・`x3d`・`abc` | VOX・3DS・PMX・PMD・PCD・XYZ・OFF・AMF・VRML・X3D・Alembic を GLB に変える    |
| `fixtures`                                                          | テスト用の小さなモデル。`scripts` のスクリプトが作る                          |

Mac アプリは、専用の URL でページにファイルを渡します。ページが読めるのは、開いたモデルと、同じフォルダとその下のファイルだけです。

## 開発

`mise exec -- bun run check` で、lint・型・テスト・ライセンス・ビルド・Chromium と WebKit でのテストを実行します。ブラウザは、先に 1 回 `mise exec -- bunx playwright install chromium webkit` で入れます。CAD の形式はビルドに時間がかかるので、WASM は軽い最適化で作ります。`mise exec -- bun run check:size` は、配るときと同じ設定で作り、読み込む大きさを確かめます。

`mise exec -- bun run package` は、npm 用のパッケージ（`.tgz`）を `.artifacts` に作り、このフォルダの外の空のプロジェクトに入れて、型と Vite での組み立てを確かめます。自分のプロジェクトには `npm install <ファイル>` で入ります。`package:light` は、もうある WASM で同じことをします（テスト専用）。

`packages/viewer/package.json` のバージョンは 0.0.0 のままにします。リリースのバージョンはタグで決まります。`release.yml` の workflow が全部のテストを回し、次のタグを作り、`publish.yml` を起動します。`publish.yml` が npm に出し、GitHub Release を作ります。使う人に関わる変更は、`CHANGELOG.md` の `## Unreleased` に書きます。その中身が Release に出るので、リリースのあとに見出しを `## [0.0.1]` のようなバージョンに変え、上に新しい `## Unreleased` を足します。

形式を足すときは、`importers` にクレートを作り、2 つの関数を `importer!` で公開します。`deps` は変換に要るほかのファイルの名前を返し、`convert` は GLB に変えます。そのあと `scripts/importers.mjs`・`packages/viewer/src/importers`（`all.ts` にも。CAD は `../cad.ts`）・`packages/viewer/src/format.ts` に名前を足します。ファイルの名前は、`packages/app/src/text.ts` の `FORMATS`・`apps/desktop/src/server.rs` の `is_model`・`apps/desktop/Info.plist` にもあります。

`fixtures/tube.*` は、同じモデルを全部の形式で書き出したものです。`scripts/make-tube.py` が Blender で作り、Blender が書き出せない形式は `scripts/make-more-tubes.py` が作ります。CAD の `fixtures/bracket.*` は `scripts/make-cad.py`、`fixtures/house.vox` は `scripts/make-vox.py`、`fixtures/splats*` は `scripts/splats.mjs` が作ります。

依存に使えるライセンスは `license-allowlist.json` にあるものだけです。npm のパッケージとクレートの両方を調べ、ほかのものがあれば失敗します。依存を変えたら `mise exec -- bun run notices` を実行します。

本物のアプリをスクリプトから確かめるときは、`node scripts/build-app.mjs --probe` で組み立てます。使い方は `apps/desktop/src/probe.rs` にあります。

## 要望と弱点の連絡

issue は歓迎します。PR は受け付けません（[CONTRIBUTING.md](CONTRIBUTING.md)）。弱点を非公開で知らせる方法は [SECURITY.md](SECURITY.md) にあります。どちらも英語です。

## ライセンス

[MIT](LICENSE)。ほかの人のコードのライセンスは [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES) にあります。
