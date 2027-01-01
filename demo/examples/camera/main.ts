import { type CameraState, createViewer } from "miru3d";
import model from "../../src/orrery.glb?url";

const canvas = document.querySelector("canvas") as HTMLCanvasElement;
const buttons = document.querySelectorAll<HTMLButtonElement>("[data-place]");

const place = (target: number[], yaw: number, pitch: number, away: number): CameraState => {
  const side = [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)];
  const eye = target.map((t, i) => t + (side[i] ?? 0) * away);
  return { eye, target, fov: 28, near: away / 50, far: away * 20 };
};
const PLACES: Record<string, CameraState> = {
  whole: place([0, 0.118, 0], 0.5, 0.32, 0.95),
  sun: place([0, 0.212, 0], 0.35, 0.12, 0.19),
  base: place([0.045, 0.02, 0.06], 0.62, 0.42, 0.25),
  gears: place([0, 0.125, 0], 0.9, 0.5, 0.27),
};

const viewer = await createViewer(canvas, { environment: {}, shadows: {}, toneMapping: {} });
await viewer.load(model, { autoplay: false, camera: PLACES.whole });

let frame = 0;
function flyTo(end: CameraState) {
  cancelAnimationFrame(frame);
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return viewer.setCamera(end);
  const start = viewer.camera;
  const began = performance.now();
  const step = (now: number) => {
    const t = Math.min(Math.max(now - began, 0) / 900, 1);
    const k = 1 - (1 - t) ** 3; // fast at first, and then slower
    const mix = (from: readonly number[], to: readonly number[]) =>
      from.map((x, i) => x + ((to[i] ?? x) - x) * k);
    viewer.setCamera({
      ...end,
      eye: mix(start.eye, end.eye),
      target: mix(start.target, end.target),
    });
    if (t < 1) frame = requestAnimationFrame(step);
  };
  frame = requestAnimationFrame(step);
}

for (const button of buttons)
  button.onclick = () => {
    for (const other of buttons) other.ariaPressed = `${other === button}`;
    flyTo(PLACES[button.dataset.place ?? ""] ?? viewer.camera);
  };
// Whoever takes the model in the hand stops the flight.
for (const type of ["pointerdown", "wheel"])
  canvas.addEventListener(type, () => cancelAnimationFrame(frame), { passive: true });
