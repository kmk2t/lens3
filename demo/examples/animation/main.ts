import { createViewer } from "miru3d";
import model from "../../../fixtures/moves.glb?url";

const get = <E extends HTMLElement>(selector: string) => document.querySelector(selector) as E;
const choice = get<HTMLSelectElement>("#choice");
const play = get<HTMLButtonElement>("#play");
const time = get<HTMLInputElement>("#time");
const now = get<HTMLOutputElement>("#now");

const viewer = await createViewer(get<HTMLCanvasElement>("canvas"), { shadows: {} });
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;

// After every play, pause and change of the animation
viewer.addEventListener("play", () => {
  play.ariaPressed = `${viewer.playing}`;
  time.max = `${viewer.animations[viewer.animation]?.duration}`;
});
// With every step of it
viewer.addEventListener("time", () => {
  time.valueAsNumber = viewer.time;
  now.value = viewer.time.toFixed(2);
});

await viewer.load(model, { autoplay: false, camera: { yaw: 0.25, pitch: 0.15 } });
choice.append(...viewer.animations.map(({ name }, i) => new Option(name, `${i}`)));
viewer.pause();
if (!calm) viewer.play();

choice.onchange = () => viewer.play(Number(choice.value));
play.onclick = () => (viewer.playing ? viewer.pause() : viewer.play());

function goTo(seconds: number) {
  viewer.pause();
  viewer.seek(seconds);
}
time.oninput = () => goTo(time.valueAsNumber);
get("#back").onclick = () => goTo(viewer.time - 1 / 30);
get("#forward").onclick = () => goTo(viewer.time + 1 / 30);
