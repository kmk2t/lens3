# カメラと操作

モデルを最初にどこから見せるか、マウス・指・キーでどこまで動かせるか、どのキーが何をするか。

[![](../../examples/camera/preview.webp) 動かしてみる: 寄るカメラ](../../examples/camera/)

[動かしてみる: 触れる範囲を決める](../../examples/limits/)

## 最初の見え方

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

## マウス・タッチ・キー

`controls` は、マウス・タッチ・キーの操作です。`false` で無しになり、オブジェクトで一部を変えられます。`yaw` と `pitch` はカメラを回せる範囲で、`viewer.rotate` もこれを守ります。`keys` はイベントの `key` の名前で書き、`false` にしたキーはページに任せます。最初は、矢印で回す、Shift と矢印で動かす、`+` と `-` で拡大と縮小、`f` で全体を表示、Space で再生と停止です。キーを差し替えると、Shift と一緒に押したときの動作も置き換わります。キーは canvas にフォーカスがあるときに効くので、canvas に `tabindex` を付けてください。

## 動かせる範囲と、そろった最初のコマ

モデルの見せ方を自分で決めているアプリは、残りも指定できます。

```js
const viewer = await createViewer(canvas, {
  controls: {
    zoom: [0.5, 2], // 半分の距離から 2 倍の距離まで
    pan: false, // モデルはいつも真ん中
    drag: [0.009, 0.007], // 1 ピクセルで回すラジアン。横と縦
  },
});
// 最初のコマから、画像が全部あり、動きは 0.9 秒の形
await viewer.load("model.glb", { waitForImages: true, autoplay: false, time: 0.9 });
```

`zoom` は、`load`・`setCamera`・`fit` が最後にカメラを置いた距離から数えます。マウス・タッチ・キーと `viewer.zoom` の全部が守ります。`pan: false` にすると、そのどれでも、`viewer.pan` でも、カメラは横に動きません。`drag` はマウスと 1 本指の速さで、書かなければ 0.008 です。

`waitForImages` が無ければ、先に形が出て、画像は展開できたものから出ます。付けると、全部そろうまで前のモデルが残ります。その間は、展開した画像を全部同時に持つので、メモリを多く使います。
