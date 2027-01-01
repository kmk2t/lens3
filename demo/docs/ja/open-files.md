# ファイルを開く

`load` は、URL・ファイルの中身・使う人が落とした（選んだ）ファイルからモデルを出し、足りないファイルの名前を教えます。

[![](../../examples/open-files/preview.webp) 動かしてみる: 落として開く](../../examples/open-files/)

## load に渡すもの

`load` には、URL、ファイルの中身、または使う人が選んだ・落としたファイルを渡します。ファイルがいくつかあるときは、その中のモデルを開き、ほかのファイルはモデルが書いている名前で探します。

```js
import { filesFromDrop, modelFiles, withFiles } from "miru3d";

input.onchange = () => input.files.length && viewer.load(input.files);
canvas.ondragover = (e) => e.preventDefault(); // 無いと、ブラウザがファイルを開いてしまう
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

OBJ や `.gltf` は、画像などの別のファイルを使うことがよくあります。一緒に選んでもらうか、フォルダごと落としてもらってください。glTF のほかは、[変換の部品](formats.md)が要ります。

## 自分のサーバーのファイル

モデルは、隣のファイルのほかに、`../` で同じサーバーの別の道も指せます。それが自分のページと同じサーバーなら、ブラウザは cookie を付けて読みに行きます。そこに置いた他人のモデルを開くときは、気を付けてください。ほかのサーバーのファイルは読みません。モデルが指すファイルの読み込みをサーバーが転送したときは断り、`info.missing` と `info.redirected` に名前を入れます。モデル本体の転送には従います。

## ほかの場所で見つけたファイルと、読む量の上限

`info.elsewhere` は、モデルが書いている場所に無く、名前だけで見つけたファイルです。1 つのモデルで探す名前は 10,000 個まで、読む量は約 4 GB までです（別の名前で同じ中身がまた来た分は 512 MB まで）。残りは見つからなかったものとして扱います。
