import type { Viewer } from "./index.ts";

const TURN = 0.008;
const STEP = 0.12;

/**
 * - one finger or the left button turns, two fingers or the right button move sideways
 * - the wheel or a pinch zooms
 * - with the focus on the canvas: arrows turn, Shift + arrows move, + and - zoom, F shows
 *   everything, Space plays and pauses
 */
export function listen(viewer: Viewer, signal: AbortSignal): void {
  const { canvas } = viewer;
  const options = { signal, passive: false };
  const points = new Map<number, { x: number; y: number }>();
  let panning = false;
  canvas.style.touchAction = "none";

  /** The middle of the fingers, and how far apart they are */
  const fingers = () => {
    const [a = { x: 0, y: 0 }, b = a] = points.values();
    return {
      ...{ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 },
      spread: Math.hypot(a.x - b.x, a.y - b.y) || 1,
    };
  };
  const pan = (dx: number, dy: number) =>
    viewer.pan(-dx / (canvas.clientHeight || 1), dy / (canvas.clientHeight || 1));

  const down = (e: PointerEvent) => {
    canvas.setPointerCapture(e.pointerId);
    points.set(e.pointerId, { x: e.clientX, y: e.clientY });
    panning = e.button === 2 || e.button === 1;
  };
  const move = (e: PointerEvent) => {
    if (!points.has(e.pointerId)) return;
    const last = fingers();
    points.set(e.pointerId, { x: e.clientX, y: e.clientY });
    const now = fingers();
    const [dx, dy] = [now.x - last.x, now.y - last.y];
    if (points.size > 1) {
      pan(dx, dy);
      viewer.zoom(last.spread / now.spread);
    } else if (panning) pan(dx, dy);
    else viewer.rotate(-dx * TURN, dy * TURN);
  };
  const up = (e: PointerEvent) => points.delete(e.pointerId);
  const wheel = (e: WheelEvent) => {
    e.preventDefault();
    // ctrlKey means a pinch on a trackpad, which comes in small steps.
    viewer.zoom(Math.exp(e.deltaY * (e.ctrlKey ? 0.01 : 0.002)));
  };
  const key = (e: KeyboardEvent) => {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const arrows: Record<string, [number, number]> = {
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
      ArrowUp: [0, 1],
      ArrowDown: [0, -1],
    };
    const arrow = arrows[e.key];
    if (arrow && e.shiftKey) viewer.pan(arrow[0] * 0.05, arrow[1] * 0.05);
    else if (arrow) viewer.rotate(arrow[0] * STEP, arrow[1] * STEP);
    else if (e.key === "+" || e.key === "=" || e.key === ";") viewer.zoom(1 / 1.15);
    else if (e.key === "-") viewer.zoom(1.15);
    else if (e.key === "f" || e.key === "F") viewer.fit();
    else if (e.key === " ") {
      if (viewer.playing) viewer.pause();
      else viewer.play();
    } else return;
    e.preventDefault();
  };
  canvas.addEventListener("pointerdown", down, options);
  canvas.addEventListener("pointermove", move, options);
  canvas.addEventListener("pointerup", up, options);
  canvas.addEventListener("pointercancel", up, options);
  canvas.addEventListener("wheel", wheel, options);
  canvas.addEventListener("keydown", key, options);
  // The right button is for moving.
  canvas.addEventListener("contextmenu", (e) => e.preventDefault(), options);
}
