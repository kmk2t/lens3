# 動き

モデルの動きを選び、再生・停止し、好きな時間へ飛びます。ボタンは自分で作ります。

[![](../../examples/animation/preview.webp) 動かしてみる: 動きを操る](../../examples/animation/)

## 再生・停止・時間

`load` は最初の動きを再生し、`pause` まで繰り返します。`autoplay: false` なら、始まりの形か、渡した `time` の形で止まっています。

```js
await viewer.load("model.glb", { autoplay: false, time: 0.5 });
for (const { name, duration } of viewer.animations) console.log(name, duration);

viewer.play("Walk"); // 名前か番号で選ぶ。始めから
viewer.pause();
viewer.play(); // 続きから
viewer.seek(1.5); // 秒。再生中でも停止中でも
```

`viewer.animation` は選んでいる動きの番号、`viewer.playing` は再生中かどうか、`viewer.time` は今の時間（秒）です。モデルに無い名前を渡したときは、何も変わりません。

## 時間のスライダー

`play` は、再生・停止・動きの切り替えのたびに、`time` は時間が進むたびに届きます。`load` も再生を始めるので、最初の `load` の前に登録します。

```html
<input type="range" step="any" />
```

```js
viewer.addEventListener("play", () => {
  button.textContent = viewer.playing ? "停止" : "再生";
  slider.max = viewer.animations[viewer.animation]?.duration ?? 0;
});
viewer.addEventListener("time", () => {
  slider.value = viewer.time;
});
button.onclick = () => (viewer.playing ? viewer.pause() : viewer.play());
slider.oninput = () => {
  viewer.pause();
  viewer.seek(slider.valueAsNumber);
};
```

## 動きを減らす設定

端末で「動きを減らす」を選んでいる人には、自分で再生してもらいます。

```js
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
await viewer.load("model.glb", { autoplay: !calm });
```
