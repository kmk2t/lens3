# Errors

The codes of what can go wrong while a model is shown, changed or saved.

## When a model cannot be shown

What goes wrong has a code, so that a page can say it in its own words:

```js
import { ViewerError } from "miru3d";

const status = document.querySelector("#status");
const sentences = { format: "This is not a 3D model.", "too-large": "This model is too large." }; // and so on

try {
  const info = await viewer.load(url, { signal });
  status.textContent = info.missing.length ? `Not found: ${info.missing.join(", ")}` : "";
} catch (e) {
  // Stopped by the signal, or another model was opened in the meantime
  if (signal.aborted || e.name === "AbortError") return;
  if (!(e instanceof ViewerError)) throw e;
  // truncated, format, version, broken, empty, too-large, missing, part, read, gpu, crashed
  status.textContent = e.code === "missing" ? `It needs ${e.files.join(", ")}` : sentences[e.code];
}
```

When a model cannot be shown, the one before it stays. Only after `crashed` is every viewer of the page over, and the page has to be loaded again. `viewer.dispose()` gives back the memory and
the GPU.

| Code        | What happened                                                                                                 |
| ----------- | ------------------------------------------------------------------------------------------------------------- |
| `truncated` | The file ends before its data does. It may not have been copied completely                                    |
| `format`    | This is not glTF, and there is no importer for it. `format` says what it is, if known                         |
| `version`   | It is glTF, but not 2.0                                                                                       |
| `broken`    | The contents do not hold together                                                                             |
| `empty`     | There is nothing to draw in it                                                                                |
| `too-large` | It takes more memory than a page can have, or an image is larger than miru3d or the GPU takes                 |
| `missing`   | The shape itself is in other files, which were not found. `files` has their names                             |
| `part`      | A part of miru3d could not be loaded. Trying again may help, unless it is one that `miru3d/glb` does not have |
| `read`      | The model or the image itself could not be read                                                               |
| `gpu`       | WebGL refused something                                                                                       |
| `crashed`   | The WebAssembly stopped in the middle. No model opens until the page is loaded again                          |

## When a model cannot be edited

`miru3d/edit` throws an `EditError`, with one of these codes. [How to edit a model](edit.md)

| Code        | What happened                                       |
| ----------- | --------------------------------------------------- |
| `no-model`  | The viewer shows no model                           |
| `splats`    | Gaussian splats cannot be edited                    |
| `read`      | The file of the model cannot be read again          |
| `broken`    | The contents of the file do not hold together       |
| `no-parts`  | Every part was deleted, so there is nothing to save |
| `too-large` | The model does not fit in a GLB, which holds 4 GB   |
