# Open files

`load` shows a model from a URL, from bytes, or from the files that a user drops or chooses, and tells which files are missing.

[![](../examples/open-files/preview.webp) Run the example: Drop a file to open it](../examples/open-files/)

## What load takes

`load` takes a URL, the bytes of a file, or the files that a user chose or dropped. With several
files, it opens the model among them and finds the others by the names that the model has for them:

```js
import { filesFromDrop, modelFiles, withFiles } from "miru3d";

input.onchange = () => input.files.length && viewer.load(input.files);
canvas.ondragover = (e) => e.preventDefault(); // or the browser opens the file itself
canvas.ondrop = async (e) => {
  e.preventDefault();
  // Folders as well, which `e.dataTransfer.files` does not have
  const model = modelFiles(await filesFromDrop(e.dataTransfer));
  const info = await viewer.load(model);
  // info.missing has the names of files that the model wants. To look in more files:
  // viewer.load(withFiles(model, moreFiles))
};
// Bytes and blobs have no name, and some formats are known by their name only.
await viewer.load(bytes, { name: "scan.xyz" });
```

An OBJ or a `.gltf` often needs its images and other files. Ask for all of them together, or for the whole folder. Everything besides glTF needs an [importer](formats.md).

## Files on your server

A model can name any file next to it, and with `../` any other path of the same server. When that is
the server of your own page, the browser sends its cookies along. So be careful with models of
strangers there. Files are not taken from other servers: when the
server redirects the request for one, it is in `info.missing` and in `info.redirected`. The model
itself may be redirected.

## Found in another place, and limits

`info.elsewhere` names the files that were found by their name only, not where the model says. For
one model, miru3d looks for up to 10,000 names and stops after about 4 GB, or after 512 MB of files
that it already has under another name. The rest counts as missing.
