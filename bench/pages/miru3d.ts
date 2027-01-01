import { createViewer } from "miru3d";
import { FOV, run } from "./bench.ts";

const canvas = document.querySelector("canvas") as HTMLCanvasElement;
const viewer = await createViewer(canvas, {
  ...{ background: 0x808080, controls: false, autoResize: false },
  importers: () => import("miru3d/importers/all").then((m) => m.default),
});

await run({
  gl: canvas.getContext("webgl2") as WebGL2RenderingContext,
  load: (file, name) => viewer.load(file, { name, autoplay: false }).then(() => {}),
  box: () => [viewer.info?.min ?? [], viewer.info?.max ?? []],
  look: (eye, target, near, far) => viewer.setCamera({ eye, target, fov: FOV, near, far }),
  duration: () => viewer.animations[0]?.duration ?? 0,
  seek: (time) => viewer.seek(time),
  draw: () => viewer.render(),
});
