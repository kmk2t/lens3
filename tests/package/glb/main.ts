import { createViewer } from "miru3d/glb";

window.viewer = await createViewer(document.querySelector("canvas") as HTMLCanvasElement);
