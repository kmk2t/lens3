import {
  type CameraState,
  createViewer,
  type FileItem,
  filesFromDrop,
  findModel,
  type Info,
  type ModelFiles,
  modelFiles,
  type Viewer,
  ViewerError,
  withFiles,
} from "miru3d";
import house from "../../fixtures/house.vox?url";
import type { Language } from "../site/bar.ts";
import dinos from "./dinos.glb?url";
import knot from "./knot.spz?url";
import { codeOf, type Light, type Look, optionsOf, showCode } from "./look.ts";
import orrery from "./orrery.glb?url";
import { type Words, words } from "./text.ts";

const SAMPLES = {
  dinos: { url: dinos, name: "dinos.glb" },
  orrery: { url: orrery, name: "orrery.glb" },
  house: { url: house, name: "house.vox" },
  knot: { url: knot, name: "knot.spz" },
};
type Sample = keyof typeof SAMPLES;
const SIDE = { yaw: 0.5, pitch: 0.3 };

function get<E extends Element = HTMLElement>(selector: string) {
  const found = document.querySelector<E>(selector);
  if (!found) throw new Error(`No ${selector}`);
  return found;
}
const all = <E extends Element = HTMLElement>(selector: string) =>
  document.querySelectorAll<E>(selector);

const canvas = get<HTMLCanvasElement>("#view");
const input = get<HTMLInputElement>("#files");
const time = get<HTMLInputElement>("#time");
const play = get("#play");
const note = get("#note");
const calm = matchMedia("(prefers-reduced-motion: reduce)");

// site/site.ts chooses the language, and writes all that is always the same.
const currentLanguage = () => document.documentElement.lang as Language;
let language = currentLanguage();
let text: Words = words[language];

const look: Look = { light: "studio", shadows: true, tone: true, exposure: 1 };
let viewer: Viewer | undefined;
let open: { name: string; sample?: Sample; files?: ModelFiles; known?: boolean } = {
  ...SAMPLES.dinos,
  sample: "dinos",
};
/** What the note says. It is a function, so that it can say it again in the other language. */
let message: (() => string) | undefined;

document.addEventListener("language", () => {
  language = currentLanguage();
  text = words[language];
  showLook();
  showInfo();
  showPlaying();
  if (message) get("#note-text").textContent = message();
  // What was said in the other language is over.
  get("#status").textContent = "";
});

function showLook() {
  get("#exposure-row").hidden = !look.tone;
  get("#exposure-value").textContent = look.exposure.toFixed(1);
  const splats = (viewer?.info?.splats ?? 0) > 0;
  get("#splat-note").hidden = !splats;
  showCode(get("#code"), codeOf(look, open.name, splats));
}
function applyLook() {
  const options: ReturnType<typeof optionsOf> = optionsOf(look);
  viewer?.setLights(options.lights);
  viewer?.setEnvironment(options.environment);
  viewer?.setShadows(options.shadows);
  viewer?.setToneMapping(options.toneMapping);
  showLook();
}
for (const radio of all<HTMLInputElement>("[name=light]"))
  radio.onchange = () => {
    look.light = radio.value as Light;
    applyLook();
  };
for (const name of ["shadows", "tone"] as const) {
  const box = get<HTMLInputElement>(`#${name}`);
  box.onchange = () => {
    look[name] = box.checked;
    applyLook();
  };
}
const exposure = get<HTMLInputElement>("#exposure");
exposure.oninput = () => {
  look.exposure = exposure.valueAsNumber;
  applyLook();
};

/** The middle of the samples that move, and how far they ever get from it: up, and to the sides */
const ROOM = {
  dinos: { middle: [0, 0.7, 0], up: 1, aside: 1.2, yaw: -0.08, pitch: 0.2 },
  orrery: { middle: [0, 0.118, 0], up: 0.155, aside: 0.24, yaw: 0.5, pitch: 0.32 },
};
const inRoom = (sample?: Sample) =>
  sample === "dinos" || sample === "orrery" ? sample : undefined;

// The model is in the room that the panel and the dock leave free, while the canvas goes on below them:
// it is larger than the window, by as much as its middle needs to be the middle of the room.

const stage = get("#viewer");
const room = get("#room");
/** How much of the canvas the room is: from left to right, and from top to bottom */
function share() {
  const [all, free] = [canvas.getBoundingClientRect(), room.getBoundingClientRect()];
  return { across: free.width / all.width, down: free.height / all.height };
}
function placeCanvas() {
  const [all, free] = [stage.getBoundingClientRect(), room.getBoundingClientRect()];
  const aside = free.left - (all.right - free.right);
  const down = free.top - (all.bottom - free.bottom);
  const edges = { left: aside, right: -aside, top: down, bottom: -down };
  for (const [edge, by] of Object.entries(edges))
    canvas.style.setProperty(`--${edge}`, `${Math.min(by, 0)}px`);
}
/** Shows a whole model that has no place of its own. `fit` puts it into the whole canvas. */
function fitRoom() {
  if (!viewer) return;
  viewer.fit();
  const { across, down } = share();
  const wide = canvas.clientWidth / canvas.clientHeight;
  viewer.zoom(Math.min(1, wide) / Math.min(down, across * wide));
}

/** Where all of a sample is in view, also while it moves */
function home(sample = inRoom(open.sample) ?? "orrery"): CameraState {
  const { middle, up, aside, yaw, pitch } = ROOM[sample];
  const half = Math.tan((28 * Math.PI) / 360);
  const { across, down } = share();
  const wide = (across * canvas.clientWidth) / canvas.clientHeight;
  const away = Math.max(up / down, aside / wide) / half;
  return placed(middle, yaw, pitch, away + aside / 2);
}
function placed(target: number[], yaw: number, pitch: number, away: number, fov = 28): CameraState {
  const side = [Math.sin(yaw) * Math.cos(pitch), Math.sin(pitch), Math.cos(yaw) * Math.cos(pitch)];
  const eye = target.map((t, i) => t + (side[i] ?? 0) * away);
  return { eye, target, fov, near: away / 50, far: away * 20 };
}
const CLOSER: Record<string, () => CameraState> = {
  whole: () => home(),
  glass: () => placed([0, 0.212, 0], 0.35, 0.12, 0.19),
  coat: () => placed([0.045, 0.02, 0.06], 0.62, 0.42, 0.25),
  metal: () => placed([0, 0.125, 0], 0.9, 0.5, 0.27),
};

let flight = 0;
/** Until someone moves the camera, the model stays in view when the page changes its size. */
let untouched = true;
function flyTo(end: CameraState) {
  cancelAnimationFrame(flight);
  const start = viewer?.camera;
  if (!viewer || !start) return;
  if (calm.matches) return viewer.setCamera(end);
  const began = performance.now();
  const step = (now: number) => {
    const t = Math.min(Math.max(now - began, 0) / 700, 1);
    const k = 1 - (1 - t) ** 4;
    const mix = (a: readonly number[], b: readonly number[]) =>
      a.map((x, i) => x + ((b[i] ?? x) - x) * k);
    viewer?.setCamera({
      ...end,
      eye: mix(start.eye, end.eye),
      target: mix(start.target, end.target),
      fov: start.fov + (end.fov - start.fov) * k,
    });
    if (t < 1) flight = requestAnimationFrame(step);
  };
  flight = requestAnimationFrame(step);
}
function pressCloser(name?: string) {
  for (const b of all("[data-closer]")) b.ariaPressed = `${b.dataset.closer === name}`;
}
for (const button of all("[data-closer]"))
  button.onclick = () => {
    const name = button.dataset.closer ?? "whole";
    untouched = name === "whole";
    pressCloser(name);
    flyTo(CLOSER[name]?.() ?? home());
  };
function showAll() {
  cancelAnimationFrame(flight);
  untouched = true;
  pressCloser("whole");
  if (inRoom(open.sample)) flyTo(home());
  else fitRoom();
}
get("#fit").onclick = showAll;
function moved() {
  cancelAnimationFrame(flight);
  untouched = false;
  pressCloser();
  get("#hint").classList.add("done");
}
canvas.addEventListener("pointerdown", moved);
canvas.addEventListener("wheel", moved, { passive: true });
canvas.addEventListener("keydown", (e) => {
  if (/^(Arrow|[+=;-]$)/i.test(e.key)) moved();
});
function resized() {
  placeCanvas();
  if (!untouched || !viewer?.info) return;
  if (inRoom(open.sample)) viewer.setCamera(home());
  else fitRoom();
}
let asked = 0;
const sizes = new ResizeObserver(() => {
  // In the next frame, as it changes the size of the canvas, which is observed too
  cancelAnimationFrame(asked);
  asked = requestAnimationFrame(resized);
});
for (const element of [stage, room, canvas]) sizes.observe(element);

function showPlaying() {
  play.ariaLabel = viewer?.playing ? text.pause : text.play;
  play.classList.toggle("playing", viewer?.playing ?? false);
}
function showTime() {
  const length = viewer?.animations[viewer.animation]?.duration ?? 0;
  if (!viewer || !length) return;
  time.valueAsNumber = viewer.time / length;
  time.style.setProperty("--at", `${time.valueAsNumber * 100}%`);
  time.ariaValueText = text.seconds(viewer.time.toFixed(0), length.toFixed(0));
}
play.onclick = () => (viewer?.playing ? viewer.pause() : viewer?.play());
time.oninput = () => {
  const length = viewer?.animations[viewer.animation]?.duration ?? 0;
  viewer?.pause();
  viewer?.seek(time.valueAsNumber * length);
};

function showInfo() {
  const info = viewer?.info;
  if (!info) return;
  const number = new Intl.NumberFormat(language);
  const size = new Intl.NumberFormat(language, {
    ...{ style: "unit", unitDisplay: "short", maximumSignificantDigits: 2 },
    unit: info.size < 1e6 ? "kilobyte" : "megabyte",
  }).format(info.size / (info.size < 1e6 ? 1e3 : 1e6));
  const counts = (["triangles", "splats", "points", "lines"] as const)
    .filter((kind) => info[kind] > 0)
    .map((kind) => text[kind](number.format(info[kind])));
  const name = Object.assign(document.createElement("b"), { textContent: open.name });
  const about = Object.assign(document.createElement("span"), {
    textContent: [info.format, ...counts, size].join(" · "),
  });
  get("#facts").replaceChildren(name, about);
}

function say(what?: () => string, { add = false, reload = false, bad = false } = {}) {
  message = what;
  note.hidden = !what;
  note.classList.toggle("bad", bad);
  get("#note-text").textContent = get("#status").textContent = what?.() ?? "";
  get("#note-add").hidden = !add;
  get("#note-reload").hidden = !reload;
}
get("#note-close").onclick = () => {
  say();
  canvas.focus({ preventScroll: true });
};
get("#note-reload").onclick = () => location.reload();

const short = (names: readonly string[]) =>
  names.slice(0, 4).join(", ") + (names.length > 4 ? " …" : "");

function explain(name: string, error: unknown, hasModel: boolean) {
  if (!(error instanceof ViewerError)) {
    console.error(error);
    return say(() => `${name}: ${text.errors.read}`, { bad: true });
  }
  const { code, files, format } = error;
  const why = () => {
    if (code === "missing") return `${text.errors.missing} ${short(files)}`;
    if (code !== "format") return text.errors[code];
    if (format && format in text.closed) return text.closed[format as keyof Words["closed"]];
    return hasModel ? text.errors.format : text.noModel;
  };
  say(() => `${name}: ${why()}`, {
    bad: true,
    add: code === "missing",
    reload: code === "crashed",
  });
}

let waiting: ModelFiles | undefined;
async function show(next: typeof open) {
  if (!viewer) return;
  say();
  const slow = setTimeout(() => {
    get("#loading").hidden = false;
  }, 150);
  turn += 1;
  const mine = turn;
  let info: Info;
  try {
    const sample = next.sample && SAMPLES[next.sample];
    info = await viewer.load(sample ? sample.url : (next.files ?? ""), {
      name: next.name,
      autoplay: !calm.matches,
      waitForImages: true,
      camera: inRoom(next.sample) ? home(inRoom(next.sample)) : SIDE,
    });
  } catch (error) {
    if (mine !== turn || (error as Error)?.name === "AbortError") return;
    waiting = next.files;
    return explain(next.name, error, next.known ?? true);
  } finally {
    clearTimeout(slow);
    if (mine === turn) get("#loading").hidden = true;
  }
  if (mine !== turn) return;
  cancelAnimationFrame(flight);
  if (!inRoom(next.sample)) fitRoom();
  open = next;
  waiting = next.files;
  untouched = true;
  for (const b of all("[data-sample]")) b.ariaPressed = `${b.dataset.sample === open.sample}`;
  get("#closer").hidden = open.sample !== "orrery";
  pressCloser("whole");
  get("#player").hidden = viewer.animations.length === 0;
  showInfo();
  showLook();
  showTime();
  showPlaying();
  if (info.missing.length) say(() => text.missing(short(info.missing)), { add: true });
  else get("#status").textContent = text.opened(open.name);
}
let turn = 0;

function openFiles(items: readonly (File | FileItem)[]) {
  if (items.length === 0) return;
  const files = adding && waiting ? withFiles(waiting, items) : modelFiles(items);
  adding = false;
  show({
    name: files.name.split("/").at(-1) ?? files.name,
    files,
    known: files.name !== "" && findModel(items) !== undefined,
  });
}
/** Whether the chosen files belong to the model that misses some */
let adding = false;
function choose(more: boolean) {
  adding = more;
  input.value = "";
  input.click();
}
for (const button of all("[data-do=open]")) button.onclick = () => choose(false);
get("#note-add").onclick = () => choose(true);
input.onchange = () => openFiles([...(input.files ?? [])]);

for (const button of all("[data-sample]"))
  button.onclick = () => {
    const sample = button.dataset.sample as Sample;
    show({ name: SAMPLES[sample].name, sample });
  };

const hasFiles = (e: DragEvent) => e.dataTransfer?.types.includes("Files") ?? false;
const dropping = (on: boolean) => document.body.classList.toggle("dropping", on);
addEventListener("dragover", (e) => {
  if (!hasFiles(e)) return;
  e.preventDefault();
  dropping(true);
});
addEventListener("dragleave", (e) => {
  if (!e.relatedTarget) dropping(false);
});
addEventListener("drop", async (e) => {
  if (!hasFiles(e) || !e.dataTransfer) return;
  e.preventDefault();
  dropping(false);
  const items = await filesFromDrop(e.dataTransfer);
  adding = false;
  openFiles(items);
});

for (const button of all("[data-copy]"))
  button.onclick = async () => {
    const code = button.dataset.copy === "code";
    await navigator.clipboard.writeText(
      code ? codeOf(look, open.name, (viewer?.info?.splats ?? 0) > 0) : "npm install miru3d",
    );
    button.textContent = get("#status").textContent = text.copied;
    setTimeout(() => {
      button.textContent = code ? text.copyCode : text.copy;
    }, 1600);
  };

// Beside the model there is a panel. Without the place for it, its two parts are sheets that open from
// below. style.css has the same condition.
const narrow = matchMedia("(max-width: 62rem), (max-height: 34rem)");
const sheets = [get("#look"), get("#codes")];
function setSheets() {
  for (const sheet of sheets) sheet.popover = narrow.matches ? "auto" : null;
}
narrow.addEventListener("change", setSheets);
setSheets();
const unfold = get("#unfold");
unfold.onclick = () => {
  unfold.ariaExpanded = `${unfold.ariaExpanded !== "true"}`;
};

placeCanvas();
showLook();
try {
  viewer = await createViewer(canvas, {
    ...optionsOf(look),
    controls: { keys: { f: showAll } },
    importers: () => import("miru3d/importers/all").then((m) => m.default),
  });
  viewer.addEventListener("play", showPlaying);
  viewer.addEventListener("time", showTime);
  viewer.addEventListener("error", ({ detail }) => explain(open.name, detail, true));
  await show(open);
} catch (error) {
  console.error(error);
  say(() => text.noWebgl, { bad: true });
}
