# Camera and controls

Where a model is seen from in its first frame, how far the mouse, touch and keys move the camera, and which keys do what.

[![](../examples/camera/preview.webp) Run the example: A camera that moves closer](../examples/camera/)

[Run the example: Limits for the camera](../examples/limits/)

## The first view

The page can decide about the first view, and how far the controls go:

```js
const home = { yaw: -0.5, pitch: 0.25 };
const viewer = await createViewer(canvas, {
  camera: home,
  controls: {
    yaw: [-1.2, 1.2],
    pitch: [0, 1.35],
    keys: {
      ArrowLeft: (viewer) => viewer.rotate(0.1, 0), // the other way round
      ArrowRight: (viewer) => viewer.rotate(-0.1, 0),
      r: (viewer) => viewer.setCamera(home),
      " ": false, // Space scrolls the page
    },
  },
});
// An exact place, for this model only
const camera = { eye: [0, 1, 4], target: [0, 0.5, 0], fov: 24, near: 0.1, far: 80 };
await viewer.load("model.glb", { camera });
```

`camera` is there from the first frame on, also while the images of the model are still loading. It is
either an exact place, as in `viewer.camera`, or a side to look from with the whole model in view:
`yaw` 0 is from +Z, the front of a glTF, and `pitch` 0 is level, both in radians. The one of
`createViewer` is for every model that `load` gets without a `camera` of its own; with `keep: true`, the
view stays as it is. Without any, `load`
chooses the side and puts the whole model in view.

## Mouse, touch and keys

`controls` are the mouse, touch and keys: `false` for none, or an object that changes some of it. `yaw`
and `pitch` are how far they turn the camera, and `viewer.rotate` keeps to that too. `keys` go by the
`key` of the event; a key with `false` is left to the page. At first, the arrows turn, Shift with the
arrows moves, `+` and `-` zoom, `f` shows everything, and Space plays and pauses. A key of your own takes the place of the one with Shift too. Keys need the focus: give the canvas a `tabindex`.

## Limits, and a complete first frame

An app that has a view of its own around the model can set the rest of it:

```js
const viewer = await createViewer(canvas, {
  controls: {
    zoom: [0.5, 2], // from half the distance to twice as far
    pan: false, // the model stays in the middle
    drag: [0.009, 0.007], // radians for each pixel, sideways and up
  },
});
// The first frame has all the images, and the animation at 0.9 seconds
await viewer.load("model.glb", { waitForImages: true, autoplay: false, time: 0.9 });
```

`zoom` counts from where `load`, `setCamera` or `fit` put the camera last. The mouse, touch, the keys and
`viewer.zoom` keep to it, and with `pan: false` none of them and not `viewer.pan` move the camera
sideways. `drag` is for the mouse and one finger, and 0.008 without a word.

Without `waitForImages`, the shape is there first, and each image as soon as it is decoded. With it, the
model before stays until everything is there. That takes more memory for a moment: all the decoded
images at the same time.
