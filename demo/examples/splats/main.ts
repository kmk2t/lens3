import { createViewer } from "miru3d";
import splat from "miru3d/importers/splat";
import model from "../../src/knot.spz?url";

const canvas = document.querySelector("canvas") as HTMLCanvasElement;
const viewer = await createViewer(canvas, { importers: [splat] });
const info = await viewer.load(model, { camera: { yaw: 0.5, pitch: 0.35 } });

const count = document.querySelector("#count") as HTMLElement;
count.textContent = info.splats.toLocaleString("en");
