# はじめる

miru3d は、ページの canvas に 3D モデルを出すビューアです。3 行のコードで、マウス・指・キーで回せるモデルが出ます。

ビューアは、npm のパッケージ [`miru3d`](https://www.npmjs.com/package/miru3d) として、アプリなしで使えます。

```sh
npm install miru3d
```

型つきの ES モジュールで、依存パッケージはありません。Vite 8 なら設定は要りません。GLB を出すページが読み込むのは、gzip で 170 KB 未満です。バージョンごとの変更は [CHANGELOG.md](../../../CHANGELOG.md)（英語）にあります。

## 最初のモデル

```html
<canvas tabindex="0" style="width: 100%; height: 400px"></canvas>
```

```js
import { createViewer } from "miru3d";

const viewer = await createViewer(document.querySelector("canvas"));
const info = await viewer.load("model.glb");
console.log(info.triangles, viewer.animations);
```

canvas の大きさは CSS で決めます。ビューアがそれに合わせます。`tabindex` を付けると canvas にフォーカスが入り、キーが使えます。

[![](../../examples/hello/preview.webp) 動かしてみる: 3 行で出す](../../examples/hello/)

## 次に読むもの

- [使う人のファイルを開く](open-files.md)。落としたもの・選んだもの
- glTF のほかの[形式を出す](formats.md)
- [光と影](light-and-shadows.md)と、金属に映る部屋
- [カメラと操作](camera-and-controls.md)。最初の見え方と、動かせる範囲
- 自分のボタンで[動きを再生する](animation.md)
- [モデルを直して](edit.md)、GLB で保存する

どのオプションも、細かいことは型に書いてあります。[API の一覧](https://kmk2t.github.io/miru3d/docs/reference/miru3d.html)（英語）でも読めます。

## GLB だけの小さいビューア

ふつうの GLB と glTF だけを見せるページは、ビューアを `miru3d/glb` から読み込めます。使い方は同じで、Draco と KTX2 の展開の部品と Gaussian splat だけがありません。組み立ての道具が、これらのファイル（700 KB 以上）をページと一緒に出力しなくなります。

```js
import { createViewer } from "miru3d/glb";
```

これらが要るモデルを `miru3d/glb` で開くと、コードが `part` の `ViewerError` になります。`miru3d` では、要るモデルを開いたときにだけ読み込みます。
