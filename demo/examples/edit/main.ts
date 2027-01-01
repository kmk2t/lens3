import { createViewer } from "miru3d";
import { startEditor } from "miru3d/edit";
import chair from "../../../fixtures/chair.glb?url";

const get = <E extends HTMLElement>(selector: string) => document.querySelector(selector) as E;
const canvas = get<HTMLCanvasElement>("canvas");
const parts = get<HTMLSelectElement>("#parts");
const undo = get<HTMLButtonElement>("#undo");
const redo = get<HTMLButtonElement>("#redo");
const save = get<HTMLButtonElement>("#save");
const tools = get<HTMLFieldSetElement>("#tools");

const viewer = await createViewer(canvas, { environment: {}, shadows: {}, toneMapping: {} });
await viewer.load(chair, { camera: { yaw: 0.6, pitch: 0.3 } });
const editor = await startEditor(viewer);

// After everything that is selected, changed or taken back
function show() {
  const [selected] = editor.selectedParts;
  parts.replaceChildren(
    parts.options[0] ?? "",
    ...editor.parts.map(({ node, name }) => new Option(name, `${node}`)),
  );
  parts.value = selected ? `${selected.node}` : "";
  tools.disabled = !selected;
  undo.disabled = !editor.canUndo;
  redo.disabled = !editor.canRedo;
  save.disabled = editor.parts.length === 0; // a file needs a part
}
editor.addEventListener("change", show);
show();

// A click selects, and a drag turns the view.
let from = [0, 0];
canvas.onpointerdown = (e) => {
  from = [e.offsetX, e.offsetY];
};
canvas.onpointerup = (e) => {
  if (e.button !== 0) return;
  const [x = 0, y = 0] = from;
  if (Math.hypot(e.offsetX - x, e.offsetY - y) < 5)
    editor.select(editor.pick(e.offsetX, e.offsetY));
};
parts.onchange = () => editor.select(parts.value ? Number(parts.value) : undefined);

for (const button of tools.querySelectorAll<HTMLButtonElement>("[data-color]"))
  button.onclick = () => {
    const color = Number.parseInt(button.dataset.color ?? "", 16);
    for (const { index } of editor.materials) editor.paint(index, { color, image: false });
  };
const size = editor.size[1];
get("#up").onclick = () => editor.move({ at: editor.middle, by: [0, size / 10, 0] });
get("#down").onclick = () => editor.move({ at: editor.middle, by: [0, -size / 10, 0] });
get("#turn").onclick = () =>
  editor.move({ at: editor.middle, axis: [0, 1, 0], angle: Math.PI / 12 });
get("#delete").onclick = () => editor.remove();
undo.onclick = () => editor.undo();
redo.onclick = () => editor.redo();

save.onclick = () => {
  const glb = editor.toGlb();
  const link = document.createElement("a");
  link.href = URL.createObjectURL(glb);
  link.download = "chair-edited.glb";
  link.click();
  setTimeout(() => URL.revokeObjectURL(link.href), 10_000);
  editor.markSaved(glb);
};
