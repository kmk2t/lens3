# 光と影

太陽・空・地面、やわらかい影、金属に映す部屋や場所の画像、明るさの圧縮。数値は three.js と同じです。

[![](../../examples/light-and-shadows/preview.webp) 動かしてみる: 光と影](../../examples/light-and-shadows/)

[動かしてみる: まわりの部屋](../../examples/environment/)

## 太陽と影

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
// 影を描けない GPU もある（確かに分かるのは最初のコマのあと）。そのときも、モデルは影なしで出る
if (!viewer.castsShadows) canvas.classList.add("flat");
// あとからも変えられる。書かなかったものは最初の値になる。引数なしの setShadows は影を消す
viewer.setLights({ sky: { intensity: 0.4 } });
viewer.setShadows();
```

数値は three.js と同じです。`sky` と `ground` は `HemisphereLight` の 2 つの色で、強さは別々に書きます。太陽は `DirectionalLight` で、`position` を `from` に書きます。太陽は 4 つまでで、影を落とすのは 1 つ目です。影は、モデル自身と、影だけが見える床に落ちます（`floor: false` で床なし）。`strength` は影が太陽の光をどれだけ奪うか、`blur` はやわらかい縁の幅（モデルの大きさに対する割合）です。点・線・Gaussian splat と、alpha で半分より透けた面は影を落とさず、splat の上にも影は出ません。ガラス（`KHR_materials_transmission`）は、ほかの形と同じ濃さの影を落とします。影を描き直すのは、カメラ以外のものが動いたときだけです。

## まわりの部屋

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

## 場所の画像

部屋の代わりに、ページが持つ画像も置けます。まわり全体を写した Radiance 形式のファイル（`.hdr`。圧縮あり・なし）で、three.js の正距円筒（equirectangular）のテクスチャと同じ向きに貼ります。miru3d は画像を 1 枚も同梱しません。画像を読む部品は、画像を渡したときだけ読み込みます。

```js
// URL・Blob・ファイルの中身
await viewer.setEnvironment({ image: "studio.hdr", intensity: 0.8 });
```

このとき `color` と `panels` は使いません。画像は promise が解決した時点で置かれます。その前にもう一度 `setEnvironment` を呼ぶと、あとの呼び出しが残り、前の promise は何もせず解決します（失敗にする `load` とは違います）。読めない画像では、`setEnvironment` が理由の分かる `ViewerError` で失敗し、前の光が残ります。`createViewer` の指定に書いた画像が読めないときは、`createViewer` が同じように失敗します。画像が読めなくてもモデルを表示したいページは、あとから `setEnvironment` で渡してください。`new Viewer`（先に `await loadViewer()` が要ります）は画像を待ちません。画像なしで始め、読めた時点で置き、読めなければ `error` イベントで知らせます。画像の大きさは 8192 × 4096 画素までで、幅と高さは GPU が扱える最大のテクスチャを超えられません。

## トーンマッピング

白より明るいところは切り捨てるので、日なたの白い面は濃淡が消えます。three.js と同じ明るさの圧縮（tone mapping）で、濃淡を戻せます。

```js
const viewer = await createViewer(canvas, { toneMapping: { type: "neutral", exposure: 1.08 } });
// あとからも変えられる。引数なしなら、最初と同じで圧縮なし
viewer.setToneMapping({ type: "linear", exposure: 1.5 });
```

`neutral` は three.js の `NeutralToneMapping` で、ほとんどの色をそのまま残します。`linear` は `LinearToneMapping` で、露出だけを掛けます。`exposure` は `toneMappingExposure` で、書かなければ 1 です。光を受けない材質も含めて、材質のあるもの全部に掛かります。背景・格子・床の影・Gaussian splat は変わりません。
