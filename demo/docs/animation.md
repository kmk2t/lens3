# Animation

Choose an animation of the model, play and pause it, and go to any moment of it, with buttons of your own.

[![](../examples/animation/preview.webp) Run the example: A player of your own](../examples/animation/)

## Play, pause and seek

`load` plays the first animation, and it repeats until `pause`. With `autoplay: false`, the model stands still at the start, or at the `time` that you give:

```js
await viewer.load("model.glb", { autoplay: false, time: 0.5 });
for (const { name, duration } of viewer.animations) console.log(name, duration);

viewer.play("Walk"); // by its name or its index, from its start
viewer.pause();
viewer.play(); // goes on from there
viewer.seek(1.5); // in seconds, playing or not
```

`viewer.animation` is the index of the chosen one, `viewer.playing` tells whether it runs, and `viewer.time` is where it is, in seconds. A name that the model does not have changes nothing.

## A slider for the time

`play` comes after every play, pause and change of the animation, and `time` with every step of it. Listen before the first `load`, which plays too:

```html
<input type="range" step="any" />
```

```js
viewer.addEventListener("play", () => {
  button.textContent = viewer.playing ? "Pause" : "Play";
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

## Less motion

Some people ask their system for less motion. Let them start the animation themselves:

```js
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
await viewer.load("model.glb", { autoplay: !calm });
```
