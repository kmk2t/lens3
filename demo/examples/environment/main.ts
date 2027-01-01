import { createViewer, type Panel } from "miru3d";
import coat from "../../../fixtures/coat.glb?url";
import glass from "../../../fixtures/glass.glb?url";
import orrery from "../../src/orrery.glb?url";

const canvas = document.querySelector("canvas") as HTMLCanvasElement;
const form = document.querySelector("form") as HTMLFormElement;
const file = form.querySelector("[name=image]") as HTMLInputElement;
const unreadable = document.querySelector("#unreadable") as HTMLElement;
const viewer = await createViewer(canvas, { toneMapping: {} });

const MODELS: Record<string, string> = { orrery, coat, glass };
const PANELS: Record<string, Panel> = {
  above: { at: [0, 6, 1], size: [7, 5], intensity: 4 },
  left: { at: [-6, 2, 3], size: [3, 6], color: 0xffd9a8, intensity: 4 },
  right: { at: [6, 2, 2], size: [3, 6], color: 0xa8d4ff, intensity: 4 },
};

async function surround() {
  const data = new FormData(form);
  const image = data.get("image") as File;
  const intensity = Number(data.get("intensity"));
  unreadable.hidden = true;
  if (image.size === 0)
    return viewer.setEnvironment({
      color: Number.parseInt(String(data.get("walls")).slice(1), 16),
      panels: data.getAll("panel").flatMap((name) => PANELS[String(name)] ?? []),
      intensity,
    });
  try {
    await viewer.setEnvironment({ image, intensity });
  } catch {
    file.value = ""; // back to the panels
    await surround();
    unreadable.hidden = false;
  }
}

async function show() {
  const model = MODELS[String(new FormData(form).get("model"))] ?? orrery;
  try {
    await viewer.load(model, { autoplay: false, camera: { yaw: 0.5, pitch: 0.3 } });
  } catch (error) {
    // Another model was chosen in the meantime.
    if ((error as Error).name !== "AbortError") throw error;
  }
}

form.oninput = surround;
for (const radio of form.querySelectorAll<HTMLInputElement>("[name=model]")) radio.onchange = show;
// The form has its first values right after this event.
form.onreset = () => setTimeout(() => Promise.all([surround(), show()]));
await Promise.all([surround(), show()]);
