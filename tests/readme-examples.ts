import {
  createViewer,
  filesFromDrop,
  modelFiles,
  type Viewer,
  ViewerError,
  withFiles,
} from "miru3d";
import { EditError, startEditor } from "miru3d/edit";
import all from "miru3d/importers/all";
import fbx from "miru3d/importers/fbx";
import mesh from "miru3d/importers/mesh";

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

export async function view(): Promise<void> {
  const home = { yaw: -0.5, pitch: 0.25 };
  const viewer = await createViewer(canvas, {
    camera: home,
    controls: {
      yaw: [-1.2, 1.2],
      pitch: [0, 1.35],
      keys: {
        ArrowLeft: (viewer) => viewer.rotate(0.1, 0),
        ArrowRight: (viewer) => viewer.rotate(-0.1, 0),
        r: (viewer) => viewer.setCamera(home),
        " ": false,
      },
    },
  });
  const camera = { eye: [0, 1, 4], target: [0, 0.5, 0], fov: 24, near: 0.1, far: 80 };
  await viewer.load("model.glb", { camera });
}

export async function inAnApp(): Promise<void> {
  const viewer = await createViewer(canvas, {
    controls: { zoom: [0.5, 2], pan: false, drag: [0.009, 0.007] },
  });
  await viewer.load("model.glb", { waitForImages: true, autoplay: false, time: 0.9 });
}

export async function tone(): Promise<void> {
  const viewer = await createViewer(canvas, { toneMapping: { type: "neutral", exposure: 1.08 } });
  viewer.setToneMapping({ type: "linear", exposure: 1.5 });
  viewer.setToneMapping();
}

export async function light(): Promise<void> {
  const viewer = await createViewer(canvas, {
    lights: {
      sky: { color: 0xffffff, intensity: 1 },
      ground: { color: 0xd8cfc0, intensity: 0.5 },
      suns: [
        { color: 0xfff6ea, intensity: 1.7, from: [-1, 6.6, 1.7] },
        { intensity: 0.9, from: [-2.5, 2.6, 5] },
      ],
    },
    shadows: { blur: 0.02, floor: { y: 0, opacity: 0.13 } },
  });
  if (!viewer.castsShadows) canvas.classList.add("flat");
  viewer.setLights({ sky: { intensity: 0.4 } });
  viewer.setShadows();
}

export async function room(): Promise<void> {
  const viewer = await createViewer(canvas, { environment: {} });
  viewer.setEnvironment({
    color: 0x9a9a98,
    panels: [
      { at: [0, 6, 0], size: [6, 6], intensity: 3 },
      { at: [-6, 2, 3], size: [2, 5], color: 0xffe2c0, intensity: 2 },
    ],
    intensity: 0.9,
  });
  viewer.setEnvironment();
  await viewer.setEnvironment({ image: "studio.hdr", intensity: 0.8 });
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
    const part = editor.pick(120, 80);
    if (part === undefined) return;
    editor.select(part);
    editor.move({ at: editor.middle, axis: [0, 1, 0], angle: Math.PI / 2 });
    const glb = editor.toGlb({ metersPerUnit: 0.001 });
    await upload(glb);
    editor.markSaved(glb);
  } catch (e) {
    if (!(e instanceof EditError)) throw e;
    status.textContent = e.code === "splats" ? "Splats cannot be edited" : e.message;
  }
}
