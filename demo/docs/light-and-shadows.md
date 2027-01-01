# Light and shadows

Suns, a sky and a ground, soft shadows, a room or an image of a place for metal to mirror, and tone mapping, with the numbers of three.js.

[![](../examples/light-and-shadows/preview.webp) Run the example: Light and shadows](../examples/light-and-shadows/)

[Run the example: The room around it](../examples/environment/)

## Suns and shadows

The page decides about the light and the shadows. Without a word about them, a model has a white sky,
a warm ground, one sun, and no shadows:

```js
const viewer = await createViewer(canvas, {
  lights: {
    sky: { color: 0xffffff, intensity: 1 },
    ground: { color: 0xd8cfc0, intensity: 0.5 },
    suns: [
      { color: 0xfff6ea, intensity: 1.7, from: [-1, 6.6, 1.7] }, // throws the shadows
      { intensity: 0.9, from: [-2.5, 2.6, 5] },
    ],
  },
  shadows: { blur: 0.02, floor: { y: 0, opacity: 0.13 } },
});
// Not every GPU can draw them, which is certain after the first frame. The model is shown all the same.
if (!viewer.castsShadows) canvas.classList.add("flat");
// Later as well. What is left out gets its default; without an argument, the shadows go away.
viewer.setLights({ sky: { intensity: 0.4 } });
viewer.setShadows();
```

The numbers are those of three.js: `sky` and `ground` are the two colors of its `HemisphereLight`, each
with an intensity of its own, and a sun is a `DirectionalLight` with its `position` as `from`. There can
be four suns, and the first one throws the shadows. They fall on the model itself, and on a floor that
shows nothing else (`floor: false` leaves it out). `strength` is how much of the sun they take away,
`blur` how wide their soft edge is, as a share of the size of the model. Points, lines, Gaussian splats
and what is more than half see-through by its alpha throw no shadow, and none falls on splats. Glass
(`KHR_materials_transmission`) does throw one, as dark as that of any other shape. Shadows are drawn
anew only when something but the camera moves.

## A room around the model

Metal has little to mirror in a sky and a ground. `environment` puts a room around the model, with walls
in one color and panels that glow. It lights the model softly from all sides and is mirrored by it, and
is not seen itself:

```js
const viewer = await createViewer(canvas, { environment: {} });
// Later as well, and a room of your own
viewer.setEnvironment({
  color: 0x9a9a98,
  panels: [
    { at: [0, 6, 0], size: [6, 6], intensity: 3 },
    { at: [-6, 2, 3], size: [2, 5], color: 0xffe2c0, intensity: 2 },
  ],
  intensity: 0.9,
});
// Without an argument, there is none, as at first.
viewer.setEnvironment();
```

`{}` is a room that suits most models. Its light takes the place of the sky and the ground, which then
shine only when they are written in `lights`, and not on metal, which mirrors the room alone. The suns
stay as they are. There can be eight panels. Each one faces [0, 0, 0], with its middle `at` a place and
its width and height as `size`. The room is far away: it looks the same from every place in the model, it
does not show the model itself in the metal, and its light throws no shadows. `intensity` is
`environmentIntensity` of three.js. A GPU that cannot draw the room shows the model with the sky and the
ground.

## An image of a place

An image of the page's own can take the place of the room: a Radiance file (`.hdr`, with or without
compression) of all around, mapped like an equirectangular texture of three.js. miru3d comes with no
image, and what reads them is loaded only when there is one.

```js
// A URL, a Blob or the bytes of the file
await viewer.setEnvironment({ image: "studio.hdr", intensity: 0.8 });
```

`color` and `panels` are not used then. The image is there when the promise resolves; when
`setEnvironment` is called again before that, the later call wins, and the earlier promise resolves
without doing anything, unlike that of `load`, which rejects. When the image cannot be read,
`setEnvironment` rejects with a `ViewerError` that says why, and the light before stays.
`createViewer` fails in the same way for an image among its options, so a page that should show the
model anyway passes it to `setEnvironment` afterwards. `new Viewer`, which needs `await loadViewer()` before it, does not wait for the image: it
starts without one, puts it there when it is read, and sends an `error` event when it cannot be. An image can have at most 8192 × 4096 pixels, and
must not be wider or higher than the largest texture of the GPU.

## Tone mapping

What is brighter than white is cut off, and a white surface in the sun has no shades left. Tone mapping
brings it back, as in three.js:

```js
const viewer = await createViewer(canvas, { toneMapping: { type: "neutral", exposure: 1.08 } });
// Later as well. Without an argument, there is none, as at first.
viewer.setToneMapping({ type: "linear", exposure: 1.5 });
```

`neutral` is its `NeutralToneMapping`, which leaves most colors as they are, and `linear` its
`LinearToneMapping`, only the exposure. `exposure` is its `toneMappingExposure`, 1 without a word. It is
for everything with a material, also when that takes no light. The background, the grid, the shadow on
the floor and Gaussian splats stay as they are.
