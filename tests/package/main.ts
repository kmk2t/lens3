import { createViewer, type Viewer } from "lens3";

declare global {
  interface Window {
    viewer?: Viewer;
  }
}

const canvas = document.querySelector("canvas") as HTMLCanvasElement;
const viewer = await createViewer(canvas, {
  importers: () => import("lens3/importers/all").then((m) => m.default),
});
const info = await viewer.load("model.glb");
console.log(info.triangles, viewer.animations);

window.viewer = viewer;
