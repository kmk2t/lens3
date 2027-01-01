import {
  createViewer,
  type FileItem,
  filesFromDrop,
  type ModelFiles,
  modelFiles,
  ViewerError,
  withFiles,
} from "miru3d";
import house from "../../../fixtures/house.vox?url";
import image from "../../../fixtures/outside/images/four colors.png?url";
import bin from "../../../fixtures/outside/outside.bin?url";
import gltf from "../../../fixtures/outside/outside.gltf?url";

const get = <E extends HTMLElement>(selector: string) => document.querySelector(selector) as E;
const input = get<HTMLInputElement>("#files");
const missing = get("#missing");
const problem = get("#problem");

const viewer = await createViewer(get<HTMLCanvasElement>("canvas"), {
  environment: {},
  shadows: {},
  toneMapping: {},
  // Nothing of them is loaded before the first file that is not glTF.
  importers: () => import("miru3d/importers/all").then((all) => all.default),
});

/** The last model, to add the files that it misses */
let model: ModelFiles | undefined;
async function open(next: ModelFiles) {
  model = next;
  let names: readonly string[] = [];
  let code = "";
  try {
    names = (await viewer.load(next)).missing;
    get("#name").textContent = next.name;
  } catch (error) {
    if ((error as Error).name === "AbortError") return; // another file came in the meantime
    if (!(error instanceof ViewerError)) throw error;
    if (error.code === "missing") names = error.files;
    else code = error.code;
  }
  missing.hidden = names.length === 0;
  get("#names").textContent = names.join(", ");
  problem.hidden = code === "";
  get("#problem-code").textContent = code;
}
const add = (files: readonly (File | FileItem)[]) => model && open(withFiles(model, files));

// Chosen: a new model, or more files for the one before
input.onchange = () => input.files?.length && open(modelFiles(input.files));
const more = get<HTMLInputElement>("#more");
more.onchange = () => add([...(more.files ?? [])]);

// Without this, choosing the same file again would be no change.
for (const field of [input, more])
  field.onclick = () => {
    field.value = "";
  };

// Dropped: files or whole folders
document.body.ondragover = (event) => event.preventDefault();
document.body.ondrop = async (event) => {
  event.preventDefault();
  if (event.dataTransfer) open(modelFiles(await filesFromDrop(event.dataTransfer)));
};

// To try it without a file at hand: a .gltf that needs two others
const fetched = async (url: string, path: string) => ({
  path,
  file: new File([await (await fetch(url)).blob()], path.split("/").at(-1) ?? path),
});
get("#try").onclick = async () => open(modelFiles([await fetched(gltf, "outside.gltf")]));
get("#add").onclick = async () => {
  // A model of the user's own: they have its files.
  if (model?.name !== "outside.gltf") return more.click();
  add([await fetched(bin, "outside.bin"), await fetched(image, "images/four colors.png")]);
};

await open(modelFiles([await fetched(house, "house.vox")]));
