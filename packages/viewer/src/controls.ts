import type { Viewer } from "./viewer.ts";

const TURN = 0.008;
const STEP = 0.12;

/** How the mouse, touch and keys move the camera. What is left out is as with `controls: true`. */
export interface Controls {
  /**
   * How far around the model the camera goes, from the least to the most, in radians as in
   * `Direction`. `rotate` keeps to it too. Default: all around
   */
  yaw?: readonly [min: number, max: number];
  /** The same for below and above. Default, and never more than: [-1.55, 1.55] */
  pitch?: readonly [min: number, max: number];
  /**
   * How close and how far the camera goes, as shares of the distance where `load`, `setCamera` or
   * `fit` put it last: with `[0.5, 2]`, from half of it to twice as far. `zoom` keeps to it too.
   * Default: from inside the model to very far
   */
  zoom?: readonly [min: number, max: number];
  /**
   * `false`: neither the user nor `pan` moves the camera sideways, and the right button is left to
   * the page. Default: true
   */
  pan?: boolean;
  /**
   * How far a drag turns the camera, in radians for each pixel of the page, or sideways and up on
   * their own. Less than 0 turns the other way. Default: 0.008
   */
  drag?: number | readonly [sideways: number, up: number];
  /** Changes some of the keys. The others stay as they are. */
  keys?: Keys;
}

/**
 * What keys do while the canvas has the focus, by the `key` of their event, such as `ArrowLeft` or
 * `r`. That is for `R` too. `false` leaves a key to the page.
 */
export type Keys = Readonly<
  Record<string, ((viewer: Viewer, event: KeyboardEvent) => void) | false>
>;

const arrow =
  (x: number, y: number) =>
  (viewer: Viewer, { shiftKey }: KeyboardEvent) =>
    shiftKey ? viewer.pan(x * 0.05, y * 0.05) : viewer.rotate(x * STEP, y * STEP);
const closer = (viewer: Viewer) => viewer.zoom(1 / 1.15);
const KEYS: Keys = {
  ArrowLeft: arrow(-1, 0),
  ArrowRight: arrow(1, 0),
  ArrowUp: arrow(0, 1),
  ArrowDown: arrow(0, -1),
  "+": closer,
  "=": closer,
  ";": closer,
  "-": (viewer) => viewer.zoom(1.15),
  f: (viewer) => viewer.fit(),
  " ": (viewer) => (viewer.playing ? viewer.pause() : viewer.play()),
};

/**
 * - one finger or the left button turns, two fingers or the right button move sideways
 * - the wheel or a pinch zooms
 * - with the focus on the canvas: arrows turn, Shift + arrows move, + and - zoom, F shows
 *   everything, Space plays and pauses
 */
export function listen(viewer: Viewer, signal: AbortSignal, controls: Controls): void {
  const keys = { ...KEYS, ...controls.keys };
  const { drag = TURN } = controls;
  const [sideways, above] = typeof drag === "number" ? [drag, drag] : drag;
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
    // The menu of the browser can swallow the end of a drag.
    if (e.pointerType === "mouse" && !e.buttons) return up(e);
    const last = fingers();
    points.set(e.pointerId, { x: e.clientX, y: e.clientY });
    const now = fingers();
    const [dx, dy] = [now.x - last.x, now.y - last.y];
    if (points.size > 1) {
      pan(dx, dy);
      viewer.zoom(last.spread / now.spread);
    } else if (panning) pan(dx, dy);
    else viewer.rotate(-dx * sideways, dy * above);
  };
  const up = (e: PointerEvent) => void points.delete(e.pointerId);
  const wheel = (e: WheelEvent) => {
    e.preventDefault();
    // ctrlKey means a pinch on a trackpad, which comes in small steps.
    viewer.zoom(Math.exp(e.deltaY * (e.ctrlKey ? 0.01 : 0.002)));
  };
  const key = (e: KeyboardEvent) => {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const work = keys[e.key] ?? keys[e.key.toLowerCase()];
    if (!work) return;
    work(viewer, e);
    e.preventDefault();
  };
  canvas.addEventListener("pointerdown", down, options);
  canvas.addEventListener("pointermove", move, options);
  canvas.addEventListener("pointerup", up, options);
  canvas.addEventListener("pointercancel", up, options);
  canvas.addEventListener("wheel", wheel, options);
  canvas.addEventListener("keydown", key, options);
  // The right button is for moving.
  if (controls.pan !== false)
    canvas.addEventListener("contextmenu", (e) => e.preventDefault(), options);
}
