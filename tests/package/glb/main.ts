import { createViewer } from "lens3/glb";

window.viewer = await createViewer(document.querySelector("canvas") as HTMLCanvasElement);
