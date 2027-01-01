# 直して保存する

モデルの部品を選び、動かす・回す・塗る・消す・元に戻す。できたものを GLB で保存します。

[![](../../examples/edit/preview.webp) 動かしてみる: 部品を直して保存](../../examples/edit/)

## 選ぶ・直す・保存する

`miru3d/edit` は、ビューアが表示しているモデルを直します。ビューアと同じで、ボタンは付いていません。次の例では、クリックした部品が 90° 回ります。

```js
import { createViewer } from "miru3d";
import { startEditor } from "miru3d/edit";

const canvas = document.querySelector("canvas");
const viewer = await createViewer(canvas);
await viewer.load("model.glb");
const editor = await startEditor(viewer);
let down = [0, 0];
canvas.onpointerdown = (e) => {
  down = [e.offsetX, e.offsetY];
};
canvas.onclick = (e) => {
  // A drag turned the camera, and ends with a click too.
  if (Math.hypot(e.offsetX - down[0], e.offsetY - down[1]) > 4) return;
  const part = editor.pick(e.offsetX, e.offsetY);
  if (part === undefined) return; // next to the model
  editor.select(part);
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

編集でできることの全部は [API の一覧](https://kmk2t.github.io/miru3d/docs/reference/edit.html#editor)（英語）に、コードの意味は[エラー](errors.md#直せないとき保存できないとき)にあります。
