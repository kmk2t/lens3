import { createViewer, type Viewer } from "miru3d";
import model from "../../../fixtures/chair.glb?url";

const canvas = document.querySelector("canvas") as HTMLCanvasElement;
const form = document.querySelector("form") as HTMLFormElement;
const camera = { yaw: 0.6, pitch: 0.3 };

let viewer: Viewer | undefined;
async function start() {
  const data = new FormData(form);
  const number = (name: string) => Number(data.get(name));
  const turn = (number("turn") * Math.PI) / 180;
  const near = number("near");

  // The limits belong to a viewer from its start, so this makes a new one on the same canvas.
  viewer?.dispose();
  viewer = await createViewer(canvas, {
    camera,
    environment: {},
    shadows: {},
    toneMapping: {},
    controls: {
      yaw: [camera.yaw - turn, camera.yaw + turn],
      pitch: [0, 1.2], // never from below
      zoom: [near, 1.5], // shares of the first distance
      pan: data.has("pan"),
      keys: {
        r: (viewer) => viewer.setCamera(camera),
        ...(data.has("keys")
          ? {}
          : { ArrowLeft: false, ArrowRight: false, ArrowUp: false, ArrowDown: false }),
      },
    },
  });
  await viewer.load(model);
}

let ready = start();
form.onchange = () => {
  ready = ready.then(start);
};
await ready;
