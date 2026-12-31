import {
  createViewer,
  filesFromDrop,
  modelFiles,
  type Viewer,
  ViewerError,
  withFiles,
} from "lens3";
import { EditError, startEditor } from "lens3/edit";
import all from "lens3/importers/all";
import fbx from "lens3/importers/fbx";
import mesh from "lens3/importers/mesh";

declare const canvas: HTMLCanvasElement;
declare const input: HTMLInputElement;
declare const status: HTMLElement;
declare function upload(file: Blob): Promise<void>;

export async function show(): Promise<void> {
  const viewer = await createViewer(canvas);
  const info = await viewer.load("/models/chair.glb");
  status.textContent = `${info.triangles} triangles`;
}

export async function formats(): Promise<Viewer[]> {
  return [
    await createViewer(canvas, { importers: [mesh, fbx] }),
    await createViewer(canvas, { importers: all }),
  ];
}

export function files(viewer: Viewer): void {
  input.onchange = () => {
    if (input.files?.length) void viewer.load(input.files);
  };
  canvas.ondrop = async (e) => {
    e.preventDefault();
    if (!e.dataTransfer) return;
    const model = modelFiles(await filesFromDrop(e.dataTransfer));
    const info = await viewer.load(model);
    if (info.missing.length) {
      input.onchange = () => viewer.load(withFiles(model, input.files ?? []));
    }
  };
  void viewer.load(new Blob(["0 0 0"]), { name: "scan.xyz" });
}

export async function tell(viewer: Viewer, url: string, signal: AbortSignal): Promise<void> {
  status.textContent = "Loading…";
  try {
    const info = await viewer.load(url, { signal });
    status.textContent = info.missing.length ? `Not found: ${info.missing.join(", ")}` : "";
  } catch (e) {
    if (signal.aborted || (e instanceof DOMException && e.name === "AbortError")) return;
    if (!(e instanceof ViewerError)) throw e;
    status.textContent =
      e.code === "missing" ? `The model needs ${e.files.join(", ")}` : `Cannot open: ${e.code}`;
  }
}

export async function replace(viewer: Viewer): Promise<void> {
  await viewer.load("/models/table.glb");
  viewer.dispose();
  viewer.dispose();
  if (viewer.disposed) status.textContent = "";
}

export async function edit(viewer: Viewer): Promise<void> {
  try {
    const editor = await startEditor(viewer);
    editor.addEventListener("change", () => {
      status.textContent = editor.unsaved ? "Unsaved" : "";
    });
    editor.select(editor.pick(120, 80));
    editor.move({ at: editor.middle, axis: [0, 1, 0], angle: Math.PI / 2 });
    const glb = editor.toGlb({ metersPerUnit: 0.001 });
    await upload(glb);
    editor.markSaved(glb);
  } catch (e) {
    if (!(e instanceof EditError)) throw e;
    status.textContent = e.code === "splats" ? "Splats cannot be edited" : e.message;
  }
}
