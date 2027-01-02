# miru3d

Mac とブラウザで動く、小さな 3D モデルのビューア。ファイルを開いて全部の向きから見て、ゲームに入れる前に、大きさ・三角形の数・骨・動き・テクスチャを確かめられます。

[English](README.md)

[![npm](https://img.shields.io/npm/v/miru3d)](https://www.npmjs.com/package/miru3d) [![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

<p align="center">
  <a href="https://kmk2t.github.io/miru3d/"><picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="demo/readme/still.webp">
    <img src="demo/readme/turn.webp" width="560" alt="miru3d で表示した 3D モデル。跳ねるゴムの恐竜 3 匹のまわりを、視点が 1 周する">
  </picture></a>
</p>

**[ブラウザで試す](https://kmk2t.github.io/miru3d/)** · **[例](https://kmk2t.github.io/miru3d/examples/)** · **[Docs](https://kmk2t.github.io/miru3d/docs/ja/)**

- **すぐ開く。** 描画は WebAssembly と WebGL2 です。
- **小さい。** Mac アプリは macOS の WebView を使い、ブラウザを同梱しません。GLB を表示するコードは gzip で 170 KB 未満です。
- **ファイルを外に送らない。** ページが自分でファイルを開き、どのサーバーとも通信しません。
- **ほかの部品は要るときだけ読む。** Draco・KTX2・FBX・USD・DAE・3MF・BVH・VOX・3DS・MMD・点群（PCD・XYZ）・OFF・AMF・VRML と X3D・Alembic・Gaussian splat の部品と、OBJ・STL・PLY をまとめた部品は、そのファイルを開いたときだけ読み込みます。

## 開けるもの

| 形式            | 表示するもの                                                                                                         | 単位と向き                                       |
| --------------- | -------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------ |
| GLB・glTF・VRM  | 下のとおり。VRM は中身の glTF として表示します                                                                       | メートル                                         |
| FBX             | 骨・モーフ・動き・色・画像（埋め込みも）                                                                             | ファイルの単位と向きを、メートルと Y 上に直す    |
| USD・USDZ       | 骨・モーフ・動き・材質・画像・ほかの USD の参照                                                                      | ファイルの単位と向きを、メートルと Y 上に直す    |
| DAE             | 骨・モーフ・動き・色・画像                                                                                           | ファイルの単位と向きを、メートルと Y 上に直す    |
| 3MF             | 部品を組み立てた形と、色・画像                                                                                       | メートルに直し、Z 上を Y 上に直す                |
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

出ないもの:

- **VRM:** トゥーンの見た目、表情、揺れものの動き
- **FBX:** ライト、曲線と曲面、コンストレイント、キャッシュ、遠くで使う簡単な形（LOD）、モーフの途中の形、1 つの部品の 2 組目の骨、重ねたテクスチャ、凹凸・金属・粗さ・陰・透明度の画像。頂点は、重みの強い順に 4 本の骨で動きます
- **USD**（USDA・USDC・USDZ も）**:** ライト、曲線と曲面、コマごとに頂点を持つメッシュ、モーフの途中の形、金属と粗さが別々の画像。細かく分けて丸める面は、粗い形のまま陰だけ滑らかにします。頂点は、重みの強い順に 4 本の骨で動きます
- **DAE:** ライト、曲線と曲面、コンストレイント、物理、穴の開いた多角形。頂点は、重みの強い順に 4 本の骨で動きます
- **3MF:** いくつかの材質を混ぜたもの。スライスやラティスの拡張が必須のファイルは開けません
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

Mac アプリとブラウザの画面は、モデルをビューアの[組み込みの部屋](demo/docs/ja/light-and-shadows.md#まわりの部屋)で照らすので、金属には部屋の壁と光るパネルが映ります。影は出ません。自分のページに入れたビューアでは、影を出せて、自分で作った部屋や景色の画像も映せます。どちらも、金属・ガラス・クリアコートにまわりの形は映りません。ファイルの中に表示できないものがあるときは、情報の欄に名前を出します。3ds Max・Maya・Cinema 4D・SketchUp・IFC のファイルを開くと、miru3d で開ける形式への書き出し方を案内します。

## ページにビューアを入れる

ビューアは、npm のパッケージ [`miru3d`](https://www.npmjs.com/package/miru3d) として、アプリなしで使えます。

```sh
npm install miru3d
```

```js
import { createViewer } from "miru3d";

const viewer = await createViewer(document.querySelector("canvas"));
const info = await viewer.load("model.glb");
console.log(info.triangles, viewer.animations);
```

モデルはマウス・指・キーで回せます。ほかの使い方は [Docs](https://kmk2t.github.io/miru3d/docs/ja/) にあります。コードを横に置いた、動く[例](https://kmk2t.github.io/miru3d/examples/)もあります。

- [はじめる](https://kmk2t.github.io/miru3d/docs/ja/)。GLB だけの小さいビューアも
- [ファイルを開く](https://kmk2t.github.io/miru3d/docs/ja/open-files.html)。落としたもの・選んだもの・足りないもの・読む量の上限
- [開ける形式](https://kmk2t.github.io/miru3d/docs/ja/formats.html)。glTF のほかの形式と、変換の部品
- [光と影](https://kmk2t.github.io/miru3d/docs/ja/light-and-shadows.html)。映す部屋と写真、トーンマッピング
- [カメラと操作](https://kmk2t.github.io/miru3d/docs/ja/camera-and-controls.html)。最初の見え方・動かせる範囲・キー
- [動き](https://kmk2t.github.io/miru3d/docs/ja/animation.html)。自分のボタンで再生する
- [直して保存する](https://kmk2t.github.io/miru3d/docs/ja/edit.html)。GLB で書き出す
- [エラー](https://kmk2t.github.io/miru3d/docs/ja/errors.html)とそのコード
- [CSP と Electron](https://kmk2t.github.io/miru3d/docs/ja/csp-and-electron.html)。一緒に配るライセンス
- API の一覧（英語）: [`miru3d`](https://kmk2t.github.io/miru3d/docs/reference/miru3d.html)・[`miru3d/edit`](https://kmk2t.github.io/miru3d/docs/reference/edit.html)・[`miru3d/glb`](https://kmk2t.github.io/miru3d/docs/reference/glb.html)・[`miru3d/importers`](https://kmk2t.github.io/miru3d/docs/reference/importers.html)

ガイドは [`demo/docs/ja`](demo/docs/ja) でも読めます。

バージョンごとの変更は [CHANGELOG.md](CHANGELOG.md)（英語）にあります。

## Mac とブラウザのアプリ

何も入れずにファイルを見るには、[ブラウザの miru3d](https://kmk2t.github.io/miru3d/) を開いて、ページにファイルを落とします。

アプリには、モデルの数字が出る欄と[編集](#モデルを直す)があります。配布ファイルは無いので、ソースから組み立てます。Xcode のコマンドラインツールの入った Mac と [mise](https://mise.jdx.dev) が要ります。残り（Rust・Bun・Node・Binaryen）は mise が、いつもの置き場所に入れます。ほかのプロジェクトからも同じものが見えます。

```sh
git clone https://github.com/kmk2t/miru3d.git
cd miru3d
mise install
mise exec -- bun install
mise exec -- bun run app      # target/miru3d.app を作る
open target/miru3d.app
```

ファイルやフォルダを窓に落とす、⌘O で選ぶ、Finder の「このアプリケーションで開く」から開きます。既定のアプリは変えません（VRM のようにほかに開けるアプリが無い形式だけは、macOS が miru3d を選びます）。アプリは約 7 MB です。署名は、組み立てた Mac の中だけで使えるものです。

開いているファイルに同じ名前で書き出すと、Mac アプリは向き・動き・再生の位置を保ったまま新しい版に替えます。

同じアプリはブラウザでも動きます。ソースのフォルダで `mise exec -- bun run wasm` を 1 回実行してから `mise exec -- bun run dev`。`.gltf` や OBJ はほかのファイルも要ることが多いので、まとめて落とすか、フォルダごと落としてください。足りないファイルがあるときは、出せるところまで表示して名前を並べます。あとから足せます。モデルが書いている場所に無いファイルは名前で探し、見つけたことを欄に出します。手元にモデルが無いときは、最初の画面の「見本を開く」で、ページに入っている小さな椅子を開けます。

アプリが読めるのは、開いたモデルと、同じフォルダとその下のファイルだけです。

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

- **GLB・glTF・VRM を開いたとき:** 直していないものは、miru3d が表示しないものも含めて全部残ります。画像と動きもそのままです。VRM は VRM のまま保存します。別の場所で名前だけで見つけた画像のうち、モデルのどこでも使っていないものだけは、GLB に入れません。
- **ほかの形式を開いたとき:** miru3d が表示しているものが残ります。ライトなど、GLB に入らないものは欄に名前を出します。
- もとのファイルの中の作者名・パスなども、そのまま残ります。人に渡す前に確かめてください。
- GLB の単位はメートルです。STL のように単位の無い形式では、もとの数字の単位を 1 回だけ聞きます。

## Rust から使う

[`importers`](importers) のクレートは、それぞれの形式を GLB に変えます。ブラウザも窓も要りません。クレートは crates.io には無いので、このリポジトリから取ります。OBJ・STL・PLY のクレートの例です。例つきの[クレートの資料](https://kmk2t.github.io/miru3d/rust/)（英語）は、`main` の内容です。

```toml
[dependencies]
miru3d-import-mesh = { git = "https://github.com/kmk2t/miru3d" }
```

```rust
use miru3d_import_mesh::{Code, convert_file};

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

`convert_file` は、モデルと、モデルが名前を書いているファイル（OBJ の MTL など）を読みます。読むのはモデルのフォルダの下だけです。

### 他人のファイルを扱う

`convert_file` は、ファイルが求めるだけのメモリを使います。小さなファイルでも、数 GB を使わせることができます。受け取ったファイルなど、自分で作っていないものには上限を付けてください。

```rust
use miru3d_import_mesh::{Limits, convert_file_within};

let mut limits = Limits::untrusted(); // 256 ファイル、128 MiB、展開後 256 MiB、メモリはおよそ 1 GiB
limits.files = 20;
let done = convert_file_within("upload-1/crate.obj", &limits)?;
```

上限を超えるものは、メモリを取る前に `Code::TooLarge` で失敗します。上限だけでは足りません。次も守ってください。

- 1 件ごとに別のフォルダに置き、変換の間は中身を変えない。モデルは、自分のフォルダとその下をすべて読めます。`Limits::untrusted()` では、モデル自身がフォルダの外へのリンクのときも失敗します（`limits.links`）。
- 別のプロセスで変換し、そのプロセスのメモリにも上限を付ける。ここの上限は、ファイルの中身から見積もったもので、測ったものではありません。プロセスが落ちても、失うのはそのファイルだけです。
- 時間がかかりすぎたら、そのプロセスを終わらせる。ここでは時間を見ていません。
- `panic = "abort"` で組み立てない。変換の部品の中の panic は、ふつうは `Code::Broken` の失敗になりますが、`abort` ではプロセスごと終わります。

### 描く

`miru3d-core` は glTF を読み、[glow](https://crates.io/crates/glow) で描きます。`gltf::Loader` がファイルから `Scene` を作り、`Viewer` が描きます。失敗の `Error` の `code` は `miru3d_core::codes` のどれかです。ブラウザでの使い方は `crates/web` にあります。

## 要望と弱点の連絡

issue は歓迎します。PR は受け付けません（[CONTRIBUTING.md](CONTRIBUTING.md)）。弱点を非公開で知らせる方法は [SECURITY.md](SECURITY.md) にあります。どちらも英語です。

## ライセンス

[MIT](LICENSE)。ほかの人のコードのライセンスは [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES) にあります。
