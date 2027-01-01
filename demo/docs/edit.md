# Edit and save

Pick parts of a model, move, turn, paint or delete them, take it back, and save the result as a GLB.

[![](../examples/edit/preview.webp) Run the example: Change parts and save](../examples/edit/)

## Pick, change and save

`miru3d/edit` changes the model that a viewer shows. Like the viewer, it has no buttons of its own.
Here, a click turns a part by 90°:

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

`select` takes one part, several, or none for the whole model. There are also `parts`, `toggle`,
`remove`, `paint`, `preview` for while something is pulled, and the event `change`. `leftOut` names
the images from `info.elsewhere` that `toGlb` does not save, because nothing uses them. A GLB is in
meters: for a model without a unit, `toGlb({ metersPerUnit: 0.001 })` says that its numbers are
millimeters. What cannot be done is an `EditError` with a code: `no-model`, `splats`, `read`,
`broken`, `no-parts`, `too-large`. An editor is for one model: it is `closed` after another model was shown,
after another `startEditor`, and after `editor.dispose()`, which shows the model as it was opened.

Everything that an editor has is in the [reference](https://kmk2t.github.io/miru3d/docs/reference/edit.html#editor), and the codes are on the page about [errors](errors.md#when-a-model-cannot-be-edited).
