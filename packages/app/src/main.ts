import {
  type Closed,
  createViewer,
  type FileItem,
  filesFromDrop,
  findModel,
  type Info,
  modelFiles,
  ViewerError,
  withFiles,
} from "lens3";
import type { Editing } from "./edit.ts";
import { fromDesktop, type Opened } from "./files.ts";
import { dimensions, fileSize, floor } from "./measure.ts";
import { button, get, list, listen, toolbar } from "./page.ts";
import sample from "./sample.glb?url&no-inline";
import { desktop, type Language, type Plain, type Words, words } from "./text.ts";

const canvas = get("#view", HTMLCanvasElement);
const stage = get(".stage", HTMLElement);
const slider = get("#time", HTMLInputElement);

/** What is on the page about the model */
interface Shown {
  name: string;
  info: Info;
  files: Opened;
  unit: { known: boolean; meters?: number };
  /** What the lines of the floor are under, once that is not where the file has it */
  box?: readonly [min: readonly number[], max: readonly number[]];
}

let shown: Shown | undefined;
/** The files that were opened last, also when they could not be shown */
let files: Opened | undefined;
let settled: { files: Opened | undefined; waiting: readonly string[] } = { files, waiting: [] };
/** The shape itself waits for these files. */
let waiting: readonly string[] = [];
let current = new AbortController();
let problem:
  | {
      say: (t: Words) => string;
      detail?: string | ((t: Words) => string);
      retry?: () => void;
      reload?: true;
      stuck?: true;
    }
  | undefined;
let loading = false;
/** The files of the model were written again, and there are changes that would be lost. */
let changed = false;
/** Of the model that is shown, also after the screen for it was left */
let editing: Editing | undefined;

// Language

const keep = (name: string, value: string) => {
  try {
    localStorage.setItem(`lens3:${name}`, value);
  } catch {
    // The page works without it.
  }
};
const kept = (name: string): string | null => {
  try {
    return localStorage.getItem(`lens3:${name}`);
  } catch {
    return null;
  }
};
const how = get("#how", HTMLElement);
const recall = (): Language => {
  const saved = kept("language");
  if (saved === "en" || saved === "ja") return saved;
  return navigator.language.toLowerCase().startsWith("ja") ? "ja" : "en";
};
let language = recall();
let t = words[language];

const touch = matchMedia("(pointer: coarse)").matches;

/** The texts that do not depend on a model */
function label(): void {
  t = words[language];
  document.documentElement.lang = language;
  for (const e of document.querySelectorAll<HTMLElement>("[data-text]")) {
    const key = e.dataset.text as Plain;
    e.textContent = t[key === "drop" && touch ? "dropTouch" : key];
  }
  for (const e of document.querySelectorAll<HTMLElement>("[data-label]")) {
    e.setAttribute("aria-label", t[e.dataset.label as Plain]);
  }
  for (const e of document.querySelectorAll('[data-do="language"]')) {
    e.setAttribute("lang", language === "ja" ? "en" : "ja");
  }
}

function translate(): void {
  label();
  showInfo();
  showNotes();
  showPlayer();
  editing?.label();
}

const askFirst = (e: Event) => e.preventDefault();
/** What the app was told last. A page that starts again has no changes. */
let told = true;
/** Marks changes that are not saved, and has them asked about before the page is closed. */
function showChanges(): void {
  const unsaved = editing?.unsaved ?? false;
  if (shown) document.title = `${unsaved ? "● " : ""}${shown.name} – lens3`;
  for (const e of document.querySelectorAll<HTMLElement>(".unsaved")) e.hidden = !unsaved;
  if (unsaved && saved) {
    saved = undefined;
    showNotes();
  }
  if (desktop) {
    if (unsaved !== told) void fetch(`/edited/${Number(unsaved)}`);
    told = unsaved;
    // Only while it is needed: a browser may not keep a page with it ready for the way back.
  } else if (unsaved) addEventListener("beforeunload", askFirst);
  else removeEventListener("beforeunload", askFirst);
}
/** Nobody asks in the app, where the page is not closed for this. */
async function restart(): Promise<void> {
  // After it stopped, nothing can be saved any more.
  const ask = desktop && editing?.unsaved && !problem?.stuck;
  if (!ask || (await editing?.leave())) location.reload();
}

// Notes over the model

function note(id: string, bold: string, rest: string, ...buttons: HTMLElement[]): void {
  const box = get(id, HTMLElement);
  const text = document.createElement("div");
  if (bold) text.append(Object.assign(document.createElement("b"), { textContent: bold }));
  if (rest) text.append(Object.assign(document.createElement("span"), { textContent: rest }));
  // Said again by a screen reader only when it changed
  const same = box.firstElementChild?.innerHTML === text.innerHTML;
  if (!bold && !rest) box.replaceChildren();
  else if (!same || box.childElementCount !== buttons.length + 1)
    box.replaceChildren(text, ...buttons);
}

let hushed = false;
let focused: Element | null = null;
const notes = get(".notes", HTMLElement);
addEventListener("focusin", (e) => {
  if (e.target instanceof Element && !notes.contains(e.target)) focused = e.target;
});
function giveBack(): void {
  const empty = document.body.dataset.screen === "empty";
  const from = focused instanceof HTMLElement && focused !== document.body ? focused : undefined;
  from?.focus();
  // One that is hidden by now does not take it.
  if (!from || document.activeElement !== from)
    get(empty ? '[data-do="files"]' : "#view", HTMLElement).focus();
}
let saved: ((t: Words) => string) | undefined;
let unsay: ReturnType<typeof setTimeout> | undefined;
/** In a browser nobody tells the page when the download is done. */
function tellSaved(name: string, image: boolean): void {
  saved = (t) => (desktop ? (image ? t.imageSaved : t.saved) : t.savedAs(name));
  say(saved(t));
  showNotes();
  clearTimeout(unsay);
  unsay = setTimeout(() => {
    saved = undefined;
    showNotes();
  }, 6000);
}

function showNotes(): void {
  const inside = notes.contains(document.activeElement);
  fillNotes();
  // The note that had the focus is gone, also by itself.
  if (inside && !notes.contains(document.activeElement)) giveBack();
}

function fillNotes(): void {
  const wait = waiting.length > 0;
  const missing = wait ? waiting : (shown?.info.missing ?? []);
  const title = wait ? t.waiting(missing.length) : t.missing(missing.length);
  const names = t.names(missing.slice(0, 20));
  const more = missing.length > 20 ? ` ${t.more(missing.length - 20)}` : "";
  const add = button(t.addFiles, () => get("#more", HTMLInputElement).click());
  // The model does not come before they do: this is what to press next.
  add.classList.toggle("primary", wait);
  get('.empty [data-do="files"]', HTMLElement).classList.toggle("primary", !wait);
  const hush = button(t.close, () => {
    hushed = true;
    fillNotes();
    const more = document.querySelectorAll<HTMLElement>('[data-do="more"]');
    const next = [...more].find((e) => e.offsetParent);
    if (next) next.focus();
    else giveBack();
  });
  hush.setAttribute("aria-label", t.closeMissing);
  if (missing.length && !hushed) note("#missing", title, names + more, add, hush);
  else note("#missing", "", "");
  for (const e of document.querySelectorAll<HTMLElement>('[data-do="more"]'))
    e.hidden = !(hushed && missing.length);
  if (saved) {
    const close = button(t.close, () => {
      saved = undefined;
      showNotes();
    });
    close.setAttribute("aria-label", t.closeSaved);
    note("#saved", saved(t), "", close);
  } else note("#saved", "", "");

  if (problem) {
    const { say, detail = "", retry, reload, stuck } = problem;
    const close = button(t.close, () => {
      problem = undefined;
      showNotes();
    });
    close.setAttribute("aria-label", t.closeError);
    note(
      "#error",
      say(t),
      typeof detail === "string" ? detail : detail(t),
      ...(retry ? [button(t.retry, retry)] : []),
      ...(reload ? [button(t.reload, () => void restart())] : []),
      ...(stuck ? [] : [close]),
    );
  } else note("#error", "", "");

  if (changed) {
    const again = button(t.loadChanged, () => files && void load(files, true));
    const stay = button(t.goOn, () => {
      changed = false;
      showNotes();
    });
    note("#changed", t.fileChanged, "", again, stay);
  } else note("#changed", "", "");

  if (loading) {
    note(
      "#loading",
      t.loading(files?.name ?? ""),
      "",
      button(t.cancel, () => current.abort()),
    );
  } else note("#loading", "", "");
}

/** The formats of programs whose files were not there to try, by the names in `Info` */
const UNTRIED: Record<string, string> = { inventor: "Inventor", catia: "CATIA V5", creo: "Creo" };

// The panel

/** What the file has and the page does not show */
function ignored(info: Info): string {
  const names = info.ignored.map((name) => {
    const faces = /^faces:(\d+)$/.exec(name)?.[1];
    if (faces) return t.faces(Number(faces));
    return t.parts[name as keyof Words["parts"]] ?? name;
  });
  return t.names(names);
}

/** Names of files, without the folders that a model may have for them */
function fileNames(paths: readonly string[], most = 10): string {
  const names = [...new Set(paths.map((path) => path.split(/[\\/]/).at(-1) ?? ""))];
  const more = names.length - most;
  return t.names(more > 0 ? [...names.slice(0, most), t.more(more)] : names);
}

function showInfo(): void {
  if (!shown) return;
  const { info } = shown;
  const number = (n: number) => n.toLocaleString(language);
  const size = info.max.map((v, i) => v - (info.min[i] ?? 0));
  const measure = dimensions(size, info.unit);
  const bytes = fileSize(info.size);
  const some = (n: number, name: string): [string, string][] => (n ? [[name, number(n)]] : []);
  list(get("#facts", HTMLElement), [
    [t.dimensions, info.unit ? measure : t.names([measure, t.noUnit])],
    ...some(info.points, t.points),
    ...some(info.splats, t.splats),
    ...some(info.lines, t.lines),
    ...(info.triangles || !(info.points || info.splats || info.lines)
      ? [[t.triangles, number(info.triangles)] as const]
      : []),
    [t.meshes, number(info.meshes), true],
    [t.bones, number(info.bones), true],
    [t.format, info.format, true],
    [t.size, info.files > 1 ? t.files(bytes, info.files) : bytes],
  ]);
  const { materials, images } = info;
  list(
    get("#materials", HTMLElement),
    materials.map((m, i) => [
      m.name || t.unnamed("material", i + 1),
      m.textured ? t.textured : t.colorOnly,
    ]),
    t.materials,
  );
  list(
    get("#textures", HTMLElement),
    images
      .filter((i) => i.state !== "missing")
      .map((i) => [
        i.name,
        i.state === "broken" ? t.broken : `${i.width} × ${i.height} ${i.type.toUpperCase()}`,
      ]),
    t.textures,
  );
  const names = ignored(info);
  get("#ignored", HTMLElement).textContent = names && `${t.ignored}: ${names}`;
  const found = fileNames(info.elsewhere);
  get("#elsewhere", HTMLElement).textContent = found && `${t.elsewhere}: ${found}`;
  const splats = info.splats > 0;
  get('[data-do="edit"]', HTMLElement).setAttribute("aria-disabled", String(splats));
  const untried = Object.values(UNTRIED).includes(info.format);
  get("#untried", HTMLElement).textContent = untried ? t.untried(info.format) : "";
}

// The animation

function showPlayer(): void {
  const { animations, animation, playing } = viewer;
  get("#player", HTMLElement).hidden = !animations.length;
  const play = get("#play", HTMLElement);
  play.toggleAttribute("data-playing", playing);
  play.setAttribute("aria-label", playing ? t.pause : t.play);
  const box = get("#animations", HTMLElement);
  const names = animations.map((a, i) => a.name || t.unnamed("animation", i + 1));
  // Kept while they are the same, so that the focus stays where it is.
  if (names.join("\n") !== [...box.children].map((e) => e.textContent).join("\n")) {
    box.replaceChildren(...names.map((name, i) => button(name, () => viewer.play(i))));
  }
  [...box.children].forEach((e, i) => {
    e.setAttribute("aria-pressed", String(i === animation));
  });
  showTime();
}

function showTime(): void {
  const { duration = 0 } = viewer.animations[viewer.animation] ?? {};
  const now = t.seconds(viewer.time.toFixed(2), duration.toFixed(2));
  slider.max = String(duration || 1);
  slider.value = String(viewer.time);
  slider.style.setProperty("--done", `${duration ? (viewer.time / duration) * 100 : 0}%`);
  slider.setAttribute("aria-valuetext", now);
  get("#clock", HTMLElement).textContent = now;
}

// The background and the floor

const BACKGROUNDS = ["light", "dark", "checker"] as const;
let background: (typeof BACKGROUNDS)[number] = matchMedia("(prefers-color-scheme: dark)").matches
  ? "dark"
  : "light";
let grid = true;

function showStage(): void {
  stage.dataset.background = background;
  viewer.setBackground({ light: 0xeceef0, dark: 0x23272b, checker: undefined }[background]);
  const colors = {
    ...{ center: 0x8b979f, line: 0xb4bdc3 },
    opacity: background === "dark" ? 0.28 : 0.7,
  };
  const { info, box = info && ([info.min, info.max] as const) } = shown ?? {};
  viewer.setGrid(grid && box ? { ...floor(...box), ...colors } : undefined);
}

// Opening

const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));

/** Until the last model that was opened is complete, or did not open */
let opening = Promise.resolve();
let busy = false;
let pending = 0;
let live = false;
let ended = Promise.withResolvers<void>();
/** What is opened after the question about the changes */
let next: [source: Opened, keep: boolean] | undefined;
/**
 * Every way to open files ends up here. The latest one wins, and what was shown before stays until
 * the new model is ready. `keep` is for a new version of the same model.
 */
/** How many times a model or the sample was asked for */
let asked = 0;
async function open(source: Opened | undefined, keep = false): Promise<void> {
  // After it stopped, no model opens until the page is loaded again, so nothing is asked either.
  if (!source || problem?.stuck) return;
  asked++;
  const asks = next !== undefined;
  next = [source, keep];
  if (asks) return;
  // While another one is loaded, the question was answered, and nothing can be changed.
  const may = busy || !editing?.unsaved || (await editing.leave());
  const last = next;
  next = undefined;
  if (may) await load(...last);
}

async function load(source: Opened, keep: boolean): Promise<void> {
  if (!pending) {
    ended = Promise.withResolvers<void>();
    opening = ended.promise;
  }
  pending += 1;
  current = new AbortController();
  const { signal } = current;
  live = true;
  files = source;
  hushed = false;
  saved = undefined;
  problem = undefined;
  changed = false;
  busy = true;
  editing?.hold(true);
  if (!keep) waiting = [];
  loading = false;
  showNotes();
  const slow = setTimeout(() => {
    if (signal !== current.signal) return;
    loading = true;
    showNotes();
  }, 300);
  try {
    // While another app is still writing the file, it is only half there.
    for (let attempt = 0; ; attempt++) {
      try {
        await show(source, keep, signal);
        break;
      } catch (e) {
        const half = e instanceof ViewerError && ["truncated", "broken", "read"].includes(e.code);
        if (!keep || !half || attempt === 3) throw e;
        await wait(700);
        signal.throwIfAborted();
        if (signal !== current.signal) return;
      }
    }
  } catch (e) {
    const crashed = e instanceof ViewerError && e.code === "crashed";
    const stopped = e instanceof DOMException && e.name === "AbortError";
    if (!crashed && (stopped || signal.aborted || signal !== current.signal)) return;
    report(e, () => void open(source, keep));
    if (e instanceof ViewerError && e.code === "missing") settled = { files, waiting };
  } finally {
    clearTimeout(slow);
    pending -= 1;
    if (signal === current.signal) {
      // More files are for the model that is shown, not for one that was not opened.
      ({ files, waiting } = settled);
      if (desktop && files?.id && files !== source) void fetch(`/back/${files.id}`);
      live = false;
      loading = false;
    }
    if (!pending) {
      ended.resolve();
      busy = false;
      editing?.hold(false);
    }
    showNotes();
  }
}

async function show(source: Opened, keep: boolean, signal: AbortSignal): Promise<void> {
  const autoplay = !matchMedia("(prefers-reduced-motion: reduce)").matches;
  const info = await viewer.load(source, { keep, autoplay, signal });
  if (info !== viewer.info) return;
  const overtaken = signal !== current.signal;
  editing?.dispose();
  editing = undefined;
  // The same model has the same unit.
  const unit = keep && shown ? shown.unit : { known: info.unit };
  shown = { name: source.name, info, files: source, unit };
  const waits = overtaken && !live && waiting.length > 0;
  if (!waits) settled = { files: source, waiting: [] };
  if (!overtaken || !(live || waits)) {
    ({ files, waiting } = settled);
    if (desktop) void fetch(`/shown/${source.id}`);
  }
  document.body.dataset.screen = "model";
  how.hidden = kept("how") !== null;
  if (!keep && !overtaken) get("#view", HTMLElement).focus({ preventScroll: true });
  showChanges();
  showStage();
  showInfo();
  showPlayer();
  if (overtaken) showNotes();
  else get("#said", HTMLElement).textContent = t.opened(source.name);
}

/** `again` is what may help. Without it, only a new start does. */
function report(e: unknown, again?: () => void): void {
  const reread = e instanceof Error && "code" in e && e.code === "read";
  const error =
    e instanceof ViewerError
      ? e
      : new ViewerError(reread ? "read" : "broken", e instanceof Error ? e.message : String(e));
  if (error.code === "missing") {
    waiting = error.files;
    return;
  }
  const retry = again && ["part", "read", "gpu"].includes(error.code) ? { retry: again } : {};
  const { format } = error;
  if (error.code === "format" && format && format in t.closed) {
    if (desktop && format === "blend") {
      const refused = error.message.includes("not with this Blender");
      const anew = refused && again ? { retry: again } : {};
      problem = { say: (t) => (refused ? t.otherBlender : t.noBlender), ...anew };
    } else problem = { say: (t) => t.closed[format as Closed] };
    return;
  }
  const detail =
    error.code === "format"
      ? // Over the first screen the note is short: the whole list is one press below it.
        (t: Words) => (shown ? t.opens : t.opensSome)
      : ["broken", "part", "gpu"].includes(error.code)
        ? error.message
        : "";
  const program = UNTRIED[format ?? ""];
  const say = (t: Words) =>
    [t.errors[error.code], ...(program ? [t.untried(program)] : [])].join(" ");
  const lost = (t: Words) => (editing?.unsaved ? t.unsavedLost : "");
  if (error.code === "crashed") {
    problem = { say, detail: lost, reload: true, stuck: true };
    editing?.lose();
    // The only thing left to do, once it is there.
    queueMicrotask(() => {
      const [said, only] = get("#error", HTMLElement).children;
      if (!said || !(only instanceof HTMLElement)) return;
      // The button says why it is there, also when the focus cuts short what was being said.
      said.id = "error-said";
      only.setAttribute("aria-describedby", said.id);
      only.focus();
    });
  } else problem = { say, detail, ...(again ? retry : { reload: true }) };
}

/** Files that came without a model belong to the one that misses some. */
function openItems(items: readonly (File | FileItem)[], add = false): void {
  const misses = waiting.length > 0 || (shown?.info.missing.length ?? 0) > 0;
  if (files && items.length && (add || (misses && !findModel(items)))) {
    void open(withFiles(files, items), waiting.length === 0);
  } else void open(items.length ? modelFiles(items) : undefined);
}

// The page

// Files may come before the viewer is ready. The last ones are opened then.
let early: Parameters<typeof openItems> | undefined;
let take: typeof openItems = (...given) => {
  early = given;
};
listen("#files", (items) => take(items));
listen("#folder", (items) => take(items));
listen("#more", (items) => take(items, true));
// `dragleave` also comes when the pointer goes over a child, so count.
let over = 0;
const hover = (by: number) => {
  over = by ? Math.max(0, over + by) : 0;
  stage.classList.toggle("over", over > 0);
};
addEventListener("dragenter", () => hover(1));
addEventListener("dragleave", () => hover(-1));
addEventListener("dragover", (e) => e.preventDefault());
addEventListener("drop", (e) => {
  e.preventDefault();
  hover(0);
  if (e.dataTransfer) void filesFromDrop(e.dataTransfer).then((items) => take(items));
});

label();
showChanges();
const startBlender = () =>
  new Worker(new URL("./blender.worker.ts", import.meta.url), { type: "module" });
const blender = { formats: ["blend" as const], start: startBlender };
// Not with the page: a glTF needs none of them.
const importers = async () => {
  const { default: all } = await import("lens3/importers/all");
  return desktop ? [...all, blender] : all;
};
const viewer = await createViewer(canvas, { importers, environment: {} }).catch((e: unknown) => {
  report(e);
  showNotes();
  throw e;
});

async function save(): Promise<void> {
  const name = `${(shown?.name ?? "lens3").replace(/\.[^.]+$/, "")}.png`;
  await write(await viewer.toBlob(), name, true);
}
const say = (text: string) => {
  const said = get("#said", HTMLElement);
  // The same words again are only said when they were gone in between.
  said.textContent = "";
  requestAnimationFrame(() => {
    said.textContent = text;
  });
};

/** How much goes to the app at once. All of a large model would be in the memory many times. */
const PART = 16 * 1024 * 1024;

/** Gives whether there is a file now. In the app, the user can choose not to save it after all. */
async function write(blob: Blob, name: string, image = false): Promise<boolean> {
  problem = undefined;
  showNotes();
  if (!desktop) {
    download(blob, name);
    tellSaved(name, image);
    return true;
  }
  const call = async (path: string, init?: RequestInit) => {
    const res = await fetch(path, init);
    if (res.status >= 500) throw new Error(await res.text());
    return res;
  };
  const { status } = await call(`/save/${shown?.files.id ?? 0}/${encodeURIComponent(name)}`);
  if (status === 409) {
    problem = { say: (t) => t.isOriginal };
    showNotes();
  }
  if (status !== 200) return false;
  try {
    for (let at = 0; at < blob.size; at += PART) {
      const body = await blob.slice(at, at + PART).arrayBuffer();
      const { ok } = await call("/write", { method: "POST", body });
      if (!ok) throw new Error("there is no file to write to");
    }
    const { ok } = await call(`/written/${blob.size}`);
    if (!ok) throw new Error("the file is gone");
  } catch (e) {
    void fetch("/discard");
    throw e;
  }
  tellSaved(name, image);
  return true;
}
function notSaved(e: unknown): void {
  const code = e instanceof Error && "code" in e ? e.code : "";
  if (code === "too-large") problem = { say: (t) => t.tooLargeGlb };
  else if (code === "no-parts") problem = { say: (t) => t.noParts };
  else problem = { say: (t) => t.notSaved, detail: e instanceof Error ? e.message : String(e) };
  showNotes();
}

function download(blob: Blob, name: string): void {
  const url = URL.createObjectURL(blob);
  Object.assign(document.createElement("a"), { href: url, download: name }).click();
  setTimeout(() => URL.revokeObjectURL(url), 10_000);
}

let starting = false;
async function edit(): Promise<void> {
  if (starting) return;
  starting = true;
  // The next model is seen before its images are there, and an editor is for one model.
  for (let last: unknown; last !== opening; ) {
    last = opening;
    await opening;
  }
  starting = false;
  if (!shown) return;
  if (shown.info.splats) {
    problem = { say: (t) => t.noSplatEdit };
    showNotes();
    return;
  }
  const model = shown;
  const { name, info, unit } = model;
  starting = true;
  try {
    if (!editing) {
      const { startEditing } = await import("./edit.ts").catch((e: unknown) => {
        throw new ViewerError("part", String(e));
      });
      const next = await startEditing(viewer, {
        words: () => t,
        unit,
        ignored: () => ignored(info),
        elsewhere: info.elsewhere,
        fileNames,
        format: info.format,
        vrm: /\.vrm$/i.test(name),
        write: (glb) => {
          const [, base = name, end = ""] = /^(.*)\.([^.]*)$/.exec(name) ?? [];
          return write(glb, `${base}-edited.${end.toLowerCase() === "vrm" ? "vrm" : "glb"}`);
        },
        failed: notSaved,
        changed: showChanges,
        stand: (...box) => {
          model.box = box;
          if (model === shown) showStage();
        },
        say,
        closed: () => get('[data-do="edit"]', HTMLElement).focus(),
      });
      // Another model was opened in the meantime.
      if (model !== shown) return next.dispose();
      editing = next;
    }
    editing.open();
  } catch (e) {
    if (model !== shown) return;
    report(e, () => {
      problem = undefined;
      showNotes();
      void edit();
    });
    showNotes();
  } finally {
    starting = false;
  }
}

const flip = (name: string): boolean => {
  const e = get(`[data-do="${name}"]`, HTMLElement);
  const on = e.getAttribute("aria-pressed") !== "true";
  e.setAttribute("aria-pressed", String(on));
  return on;
};
const actions: Record<string, () => void> = {
  // The app opens its own panel: with the path, it can also read the files next to the model.
  files: () => (desktop ? void fetch("/choose") : get("#files", HTMLInputElement).click()),
  folder: () => get("#folder", HTMLInputElement).click(),
  more: () => get("#more", HTMLInputElement).click(),
  // For someone who has no model at hand. It comes from where the page comes from.
  sample: () => {
    const mine = ++asked;
    void fetch(sample)
      .then((body) => {
        if (!body.ok) throw new Error(String(body.status));
        return body.blob();
      })
      .then(
        // What was asked for in the meantime, a model or the sample again, comes instead.
        (blob) => mine === asked && take([new File([blob], "sample.glb")]),
        // Not there or not reached: both are a file that could not be read, which may come later.
        (e) => {
          if (mine !== asked) return;
          report(Object.assign(new Error(String(e)), { code: "read" }), () => {
            problem = undefined;
            showNotes();
            actions.sample?.();
          });
          showNotes();
        },
      );
  },
  language: () => {
    language = language === "ja" ? "en" : "ja";
    keep("language", language);
    translate();
  },
  fit: () => viewer.fit(),
  grid: () => {
    grid = flip("grid");
    showStage();
  },
  background: () => {
    background = BACKGROUNDS[(BACKGROUNDS.indexOf(background) + 1) % BACKGROUNDS.length] ?? "light";
    showStage();
  },
  save: () => {
    save().catch(notSaved);
  },
  edit: () => void edit(),
  info: () => {
    get("#info", HTMLElement).hidden = !flip("info");
  },
  play: () => (viewer.playing ? viewer.pause() : viewer.play()),
};
for (const e of document.querySelectorAll<HTMLElement>("[data-do]")) {
  e.addEventListener("click", () => actions[e.dataset.do ?? ""]?.());
}
toolbar(get(".tools:not(.editing)", HTMLElement));
for (const type of ["pointerdown", "wheel", "keydown"]) {
  canvas.addEventListener(
    type,
    (e) => {
      if (how.hidden || (e as KeyboardEvent).key?.startsWith("Arrow") === false) return;
      how.hidden = true;
      keep("how", "1");
    },
    { passive: true },
  );
}
viewer.addEventListener("play", showPlayer);
viewer.addEventListener("time", showTime);
slider.addEventListener("input", () => {
  // Someone who moves the slider wants to look at that moment.
  const time = slider.valueAsNumber;
  if (viewer.playing) viewer.pause();
  viewer.seek(time);
});

let gone: ReturnType<typeof setTimeout> | undefined;
const lost: typeof problem = { say: (t) => t.lost, reload: true };
viewer.addEventListener("lost", () => {
  gone = setTimeout(() => {
    problem = lost;
    showNotes();
  }, 3000);
});
viewer.addEventListener("restored", () => {
  clearTimeout(gone);
  if (problem === lost) problem = undefined;
  showNotes();
});
viewer.addEventListener("error", ({ detail }) => {
  clearTimeout(gone);
  report(detail);
  showNotes();
});

showStage();
translate();
take = openItems;
if (early) openItems(...early);
if (desktop) {
  get('[data-do="folder"]', HTMLElement).hidden = true;
  get("#private", HTMLElement).hidden = true;
  // The app keeps the file until the page asks: at launch it arrives before the page is ready.
  addEventListener("lens3:open", () => void fromDesktop().then((f) => open(f)));
  const again = () => void open(files, waiting.length === 0);
  addEventListener("lens3:more", again);
  addEventListener("lens3:changed", () => {
    if (busy || !editing?.unsaved || files !== shown?.files) return again();
    changed = true;
    showNotes();
  });
  // The window was closed, and the answer was to save.
  addEventListener("lens3:close", async () => {
    if (problem?.stuck || !editing?.unsaved || (await editing.leave("save"))) void fetch("/quit");
  });
  await open(await fromDesktop());
}
