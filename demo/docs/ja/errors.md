# エラー

モデルを出す・直す・保存するときに、うまくいかなかったことのコードの一覧です。

## モデルを出せないとき

失敗には種類のコードが付くので、ページの言葉で伝えられます。

```js
import { ViewerError } from "miru3d";

const status = document.querySelector("#status");
const sentences = { format: "3D モデルではありません。", "too-large": "モデルが大きすぎます。" }; // ほかも同じように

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

表示できなかったときは、前のモデルがそのまま残ります。`crashed` のときだけは、ページのビューアが全部終わるので、ページを読み込み直します。`viewer.dispose()` でメモリと GPU を返します。

| コード      | 起きたこと                                                                                           |
| ----------- | ---------------------------------------------------------------------------------------------------- |
| `truncated` | ファイルが途中で切れている。コピーが終わっていないかもしれない                                       |
| `format`    | glTF ではなく、その形式の変換の部品も無い。分かるときは `format` に形式が入る                        |
| `version`   | glTF だが、2.0 ではない                                                                              |
| `broken`    | 中身のつじつまが合わない                                                                             |
| `empty`     | 描くものが入っていない                                                                               |
| `too-large` | ページで使えるメモリに入らない。または、画像が miru3d か GPU の上限より大きい                        |
| `missing`   | 形の入った別のファイルが見つからない。名前は `files` に入る                                          |
| `part`      | miru3d の部品を読み込めなかった。もう一度で直ることがある（`miru3d/glb` に無い部品のときは直らない） |
| `read`      | モデルか画像そのものを読めなかった                                                                   |
| `gpu`       | WebGL に断られた                                                                                     |
| `crashed`   | WebAssembly が途中で止まった。ページを読み直すまで、どのモデルも開けない                             |

## 直せないとき・保存できないとき

`miru3d/edit` は、次のどれかのコードが付いた `EditError` で失敗します。[モデルの直し方](edit.md)

| コード      | 起きたこと                               |
| ----------- | ---------------------------------------- |
| `no-model`  | ビューアにモデルが出ていない             |
| `splats`    | Gaussian splat は直せない                |
| `read`      | モデルのファイルをもう一度読めない       |
| `broken`    | ファイルの中身のつじつまが合わない       |
| `no-parts`  | 部品を全部消したので、保存するものが無い |
| `too-large` | GLB に入る大きさ（4 GB）を超えている     |
