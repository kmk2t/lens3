// A 3D viewer for a canvas. The work is done in Rust (crates/core); this file reads the files,
// decodes the images, keeps the time of the animation, and rebuilds everything after the GPU
// context was lost. It has no buttons and no sentences: those are up to the page.
import init, { Loader, type Model, WebViewer } from "../pkg/miru3d_web.js";
import { type Controls, listen } from "./controls.ts";
import { convert, type Importer, type Importers } from "./convert.ts";
import type { Decoder } from "./decoder.ts";
import { Kept, type Source, toFiles, ViewerError } from "./files.ts";
import type { Picture } from "./hdr.ts";
import { HOST, type Host } from "./host.ts";
import { imageType, pixelsOf } from "./image-type.ts";
import { parts } from "./parts.ts";
import type { SplatLayer } from "./splats.ts";

export type { Controls, Keys } from "./controls.ts";
export type { FromWorker, Importer, Importers, Skipped, ToWorker } from "./convert.ts";
export {
  type ErrorCode,
  type ModelFiles,
  type Note,
  type Source,
  ViewerError,
} from "./files.ts";
export type { Closed, Format, Importable } from "./format.ts";
export {
  type FileItem,
  filesFromDrop,
  findModel,
  modelFiles,
  withFiles,
} from "./model-files.ts";

export interface ViewerOptions {
  /** Handle the mouse, touch and keys on the canvas, or how to. Default: true */
  controls?: boolean | Controls;
  /** Follow the size of the canvas on the page. Default: true */
  autoResize?: boolean;
  /**
   * Where the canvas is seen from in the first frame, and every model that `load` shows without
   * `keep` and without a `camera` of its own. When left out, `load` puts the whole model in view.
   * See `setCamera`
   */
  camera?: CameraState | Direction;
  /** 0xRRGGBB. Transparent when left out */
  background?: number;
  /** What the model is lit by. See `setLights` */
  lights?: Lights;
  /**
   * None when left out. See `setEnvironment`. With an `image`, `createViewer` waits for it and fails
   * when it cannot be read; `new Viewer` does not wait, and tells with an `error` event.
   */
  environment?: Environment;
  /** None when left out. See `setShadows` */
  shadows?: Shadows;
  /** None when left out. See `setToneMapping` */
  toneMapping?: ToneMapping;
  /**
   * What reads the formats besides glTF: `[fbx, mesh]`, each the default export of
   * `miru3d/importers/…`, or the default export of `miru3d/importers/all`. When two read the same
   * format, the later one does. A function is called when the first model needs an importer, so
   * that a page that mostly shows glTF does not load the list before:
   * `() => import("miru3d/importers/all").then((m) => m.default)`
   */
  importers?: Importers;
  /** Where the .wasm file is. Default: next to this file */
  wasm?: string | URL | BufferSource;
}

export interface LoadOptions {
  /** Keep the view, the animation and its time. For a new version of the same model. */
  keep?: boolean;
  /** Play the first animation. Default: true */
  autoplay?: boolean;
  /**
   * Where the animation is in the first frame, in seconds, playing or not. Default: 0, and with
   * `keep` the time before
   */
  time?: number;
  /**
   * Show the model only when all of its images are decoded, so that no frame has a surface without
   * its image. Until then, the model before stays, and all the decoded images are in memory at the
   * same time. Images that are missing or broken do not count. Default: false
   */
  waitForImages?: boolean;
  /**
   * Where the model is seen from in its first frame. Default: the view before with `keep`, and
   * otherwise the `camera` of `createViewer`
   */
  camera?: CameraState | Direction;
  /**
   * What the file is called, such as `scan.xyz`, for bytes and a `Blob`, which have no name, and
   * for a URL that does not end in one. Some formats are known by their name only. It does not
   * choose among several files: that is `modelFiles(files, { main })`.
   */
  name?: string;
  /**
   * Stops the loading. `load` then rejects with the reason of the signal. Once the model is on the
   * screen, it only leaves out the images that are not there yet, and `load` resolves.
   */
  signal?: AbortSignal;
}

export interface CameraState {
  eye: readonly number[];
  target: readonly number[];
  fov: number;
  near: number;
  far: number;
}

/** A side to look from, in radians, with the whole model in view */
export interface Direction {
  /** Around the model. 0 is from +Z, the front of a glTF, and more is from its +X. */
  yaw: number;
  /** 0 is level, and more is from above. */
  pitch: number;
}

export interface Grid {
  size: number;
  divisions: number;
  /** The middle. Default: [0, 0, 0] */
  at?: readonly [number, number, number];
  center?: number;
  line?: number;
  opacity?: number;
}

export interface Light {
  /** 0xRRGGBB */
  color?: number;
  /** Counts like the intensity of a light in three.js, so its numbers fit here as they are. */
  intensity?: number;
}

/** How light becomes the colors on the screen */
export interface ToneMapping {
  /**
   * `neutral` brings what is brighter than white back below it, and leaves most other colors as they
   * are: `NeutralToneMapping` of three.js. `linear` has only the exposure, and cuts off what is
   * brighter than white: `LinearToneMapping`. Default: neutral
   */
  type?: "neutral" | "linear";
  /** Multiplies the light before that, like `toneMappingExposure` of three.js. Default: 1 */
  exposure?: number;
}

/** Light from far away, all in one direction */
export interface Sun extends Light {
  /** A point in the direction that it comes from, seen from [0, 0, 0]. Y is up. */
  from: readonly [number, number, number];
}

/** What is left out is as without `setLights`. */
export interface Lights {
  /** Shines on what looks up. Default: 0xffffff, 2.4, and none when there is an `environment` */
  sky?: Light;
  /** Shines on what looks down. Default: 0xd8cfc0, 2.4, and none when there is an `environment` */
  ground?: Light;
  /**
   * Up to 4, none with `[]`. The first one throws the shadows. The color and the intensity of each
   * are 0xffffff and 0.8 when they are left out. Default: one from [3, 5, 4]
   */
  suns?: readonly Sun[];
}

/**
 * What is around the model, far away: a room, or an image of a place. What is left out is as in the
 * room that `{}` stands for.
 */
export interface Environment {
  /**
   * An image of all around instead of a room: a Radiance file (`.hdr`), as a URL, a `Blob` or its
   * bytes, mapped like an equirectangular texture of three.js. `color` and `panels` are not used then.
   */
  image?: string | URL | Blob | BufferSource;
  /** Of the walls, 0xRRGGBB. Default: 0xa6a6a6 */
  color?: number;
  /** Up to 8, none with `[]`. Default: one above, and three around */
  panels?: readonly Panel[];
  /** Multiplies all of its light, like `environmentIntensity` of three.js. Default: 1 */
  intensity?: number;
}

/**
 * A panel that glows. It faces [0, 0, 0], also when the model is somewhere else. The color and the
 * intensity are 0xffffff and 1 when they are left out.
 */
export interface Panel extends Light {
  /** Its middle. Y is up. */
  at: readonly [number, number, number];
  /** Width and height */
  size: readonly [number, number];
}

export interface Shadows {
  /** How much of the first sun they take away on the model, from 0 to 1. Default: 1 */
  strength?: number;
  /**
   * How wide the soft edge is, as a share of the size of the model. 0 is sharp, and more than 0.1
   * hardly changes anything. Default: 0.02
   */
  blur?: number;
  /** Shows nothing but the shadow on it, and that only from above. It is there unless `false`. */
  floor?: ShadowFloor | false;
}

export interface ShadowFloor {
  /** The height. Default: under the model, as it is in the file */
  y?: number;
  /** How dark the shadow is, from 0 to 1. Default: 0.25 */
  opacity?: number;
  /** Of the shadow, 0xRRGGBB. Default: black */
  color?: number;
}

export interface ImageInfo {
  name: string;
  /** "png", "jpeg", "webp", "ktx2", … */
  type: string;
  width: number;
  height: number;
  state: "shown" | "missing" | "broken";
}

export interface Animation {
  name: string;
  /** In seconds */
  duration: number;
}

export interface Info {
  /** "GLB", "glTF", "VRM 0.x", "VRM 1.0", or what the importer says, such as "FBX 7.4" */
  format: string;
  /** Whether `min` and `max` are in meters. Formats such as OBJ do not say what their numbers are. */
  unit: boolean;
  /**
   * Of the pose in the file. When a few splats of many are far away from the rest, they are left
   * out.
   */
  min: readonly [number, number, number];
  max: readonly [number, number, number];
  points: number;
  /** Gaussian splats, which are neither points nor triangles */
  splats: number;
  lines: number;
  triangles: number;
  /** Nodes with a mesh */
  meshes: number;
  bones: number;
  /** Of all files that were read, in bytes */
  size: number;
  files: number;
  materials: readonly { name: string; textured: boolean }[];
  images: readonly ImageInfo[];
  /** Files that the model refers to and that were not found */
  missing: readonly string[];
  /** Those of the missing files that the server has at another address, which is not followed */
  redirected: readonly string[];
  /**
   * Files that were found in another place than the model says, by their name only, and what an app
   * that has Blender read a file took from outside of its folder
   */
  elsewhere: readonly string[];
  /** What the file has but is not shown: names of glTF extensions, `vrm:…`, and `Skipped` */
  ignored: readonly string[];
}

/**
 * `lost` and `restored` tell about the GPU context, which comes back by itself in most cases.
 * `render` comes after everything that was drawn: the camera or the model may have moved.
 * `play` comes after every play, pause and change of the animation, `time` with every step of it.
 * `error` comes when the model cannot be built again after the context was lost, and when the
 * WASM crashed, in this viewer or in another one: then every viewer is over.
 */
export interface ViewerEvents {
  lost: Event;
  restored: Event;
  render: Event;
  play: Event;
  time: Event;
  error: CustomEvent<ViewerError>;
}

export interface Viewer {
  addEventListener<K extends keyof ViewerEvents>(
    type: K,
    listener: (event: ViewerEvents[K]) => void,
    options?: AddEventListenerOptions | boolean,
  ): void;
  removeEventListener<K extends keyof ViewerEvents>(
    type: K,
    listener: (event: ViewerEvents[K]) => void,
    options?: EventListenerOptions | boolean,
  ): void;
}

let ready: Promise<unknown> | undefined;
let loaded = false;
/** The WASM stopped in the middle of something. All viewers share it, and none can go on. */
let broken: ViewerError | undefined;
const crashes = new EventTarget();

/** An image as it is in the file, in `bytes` or in another file */
interface Stored {
  name: string;
  mime: string;
  file: string;
  bytes?: Uint8Array<ArrayBuffer> | undefined;
}
/** Gives a decoded image to the GPU, or without a core only lets go of it. For one call */
type Put = (core?: WebViewer) => void;
interface Decoding {
  /** Stops the wait for files */
  quit: AbortSignal;
  wanted: () => boolean;
  /** Whether it makes sense to decode now. Default: `wanted` */
  usable?: () => boolean;
  take: (put: Put) => void;
}

const until = <T>(signal: AbortSignal, work: Promise<T>) =>
  new Promise<T>((done, fail) => {
    // Not the reason of the signal: a page can give one that looks like a crash of the WASM.
    const stop = () => fail(new DOMException("stopped", "AbortError"));
    signal.addEventListener("abort", stop, { once: true });
    if (signal.aborted) stop();
    work.then(done, fail).finally(() => signal.removeEventListener("abort", stop));
  });
/** Loaded with the first model that has splats */
let Layer: typeof SplatLayer | undefined;

export async function createViewer(
  canvas: HTMLCanvasElement,
  options: ViewerOptions = {},
): Promise<Viewer> {
  await loadViewer(options.wasm);
  const { environment, ...others } = options;
  if (environment?.image === undefined) return new Viewer(canvas, options);
  const viewer = new Viewer(canvas, others);
  await viewer.setEnvironment(environment).catch((e: unknown) => {
    viewer.dispose();
    throw e;
  });
  return viewer;
}

/** Only prepares the WASM. After this, `new Viewer(canvas)` works without waiting. */
export async function loadViewer(wasm?: ViewerOptions["wasm"]): Promise<void> {
  ready ??= init(wasm ? { module_or_path: wasm } : undefined).catch((e: unknown) => {
    ready = undefined;
    throw new ViewerError("part", String(e));
  });
  await ready;
  loaded = true;
}

/** How many images are decoded at the same time: large ones take much memory. */
const AT_ONCE = 4;
const overtaken = () => new DOMException("another model was opened", "AbortError");
/** More than 2 GB when it is decoded, which no browser gives to one image */
const MAX_PIXELS = 2 ** 29;

// biome-ignore lint/suspicious/noUnsafeDeclarationMerging: it only gives the events their types
export class Viewer extends EventTarget {
  readonly canvas: HTMLCanvasElement;
  readonly #gl: WebGL2RenderingContext;
  readonly #stop = new AbortController();
  #imageWait = new AbortController();
  readonly #observer: ResizeObserver | undefined;
  readonly #importers: Importers;
  readonly #camera: CameraState | Direction | undefined;
  readonly #limits: Controls;
  #splats: SplatLayer | undefined;
  #background: number | undefined;
  #lights: Lights | undefined;
  #environment: Environment | undefined;
  #picture: (Picture & { intensity: number }) | undefined;
  #environmentCalls = 0;
  #shadows: Shadows | undefined;
  #toneMapping: ToneMapping | undefined;
  /** From the camera to the model where the camera was put last. `zoom` is limited around it. */
  #distance: number;
  #core: WebViewer;
  #frame = 0;
  #load = 0;
  /** Stops the importer of the load before */
  #importing: AbortController | undefined;
  // Kept to build the scene again after the GPU context was lost.
  #shown: Kept | undefined;
  /** It is only shown together with its images. */
  #whole = false;
  /** For an editor of the model that is shown */
  #host: Host | undefined;
  #grid: Grid | undefined;
  #lost: PromiseWithResolvers<void> | undefined;
  #ended: ViewerError | DOMException | undefined;
  /** The core has the model. After the context was lost, it gets it again a little later. */
  #built = false;
  #info: Info | undefined;
  #animations: readonly Animation[] = [];
  #animation = 0;
  #time = 0;
  #playing = false;
  /** When the last frame of the animation was drawn */
  #last: number | undefined;

  constructor(canvas: HTMLCanvasElement, options: ViewerOptions = {}) {
    super();
    const { controls = true, autoResize = true, background, importers = [] } = options;
    if (!loaded) throw new DOMException("loadViewer() comes first", "InvalidStateError");
    if (broken) throw broken;
    const gl = canvas.getContext("webgl2", { antialias: true, alpha: true });
    if (!gl) throw new ViewerError("gpu", "WebGL2 is not available");
    this.canvas = canvas;
    this.#gl = gl;
    this.#camera = options.camera;
    this.#limits = typeof controls === "object" ? controls : {};
    this.#background = background;
    this.#lights = options.lights;
    const { environment } = options;
    this.#environment = environment?.image === undefined ? environment : undefined;
    this.#shadows = options.shadows;
    this.#toneMapping = options.toneMapping;
    let asked: Promise<readonly Importer[]> | undefined;
    const ask = (get: () => Promise<readonly Importer[]>) =>
      new Promise<readonly Importer[]>((done) => done(get())).catch((e: unknown) => {
        asked = undefined;
        throw new ViewerError("part", String(e));
      });
    this.#importers =
      typeof importers === "function"
        ? () => {
            asked ??= ask(importers);
            return asked;
          }
        : [...importers];
    this.#core = this.#create();
    if (options.camera) look(this.#core, options.camera);
    this.#distance = distanceOf(this.#core);
    const { signal } = this.#stop;
    // All of them end before the first one hears of it: its listeners may call the others.
    let told = false;
    const crashed = () => {
      if (this.#ended) return;
      told = true;
      this.#failed(broken);
    };
    const tell = () => {
      if (told) this.dispatchEvent(new CustomEvent("error", { detail: broken }));
    };
    crashes.addEventListener("crash", crashed);
    crashes.addEventListener("told", tell);
    // Not at once: the crash itself stops the signal, between the two events.
    const forget = () => {
      crashes.removeEventListener("crash", crashed);
      crashes.removeEventListener("told", tell);
    };
    signal.addEventListener("abort", () => queueMicrotask(forget));
    if (controls) listen(this, signal, this.#limits);
    const lost = (e: Event) => {
      // Without this, the browser never gives the context back.
      e.preventDefault();
      this.#lost ??= Promise.withResolvers<void>();
      this.dispatchEvent(new Event("lost"));
    };
    const restored = () =>
      this.#onRestored().catch((e: unknown) => {
        if (this.disposed || (e instanceof DOMException && e.name === "AbortError")) return;
        this.dispatchEvent(new CustomEvent("error", { detail: this.#failed(e) }));
      });
    canvas.addEventListener("webglcontextlost", lost, { signal });
    canvas.addEventListener("webglcontextrestored", () => void restored(), { signal });
    if (autoResize) {
      this.#observer = new ResizeObserver(() => {
        const ratio = Math.min(2, devicePixelRatio || 1);
        this.resize(canvas.clientWidth * ratio, canvas.clientHeight * ratio);
      });
      this.#observer.observe(canvas);
    }
    this.resize(canvas.width, canvas.height);
    if (environment?.image !== undefined) {
      this.setEnvironment(environment).catch((e: unknown) => {
        this.dispatchEvent(new CustomEvent("error", { detail: e }));
      });
    }
  }

  /**
   * Shows a model. When it cannot be shown, this rejects with a `ViewerError` and the model before
   * it stays.
   *
   * When `load` is called again before this one is done, the later call wins, and this one rejects
   * with an `AbortError`; when its `signal` stops it, with the reason of the signal. The exception is a model that is on
   * the screen already: it stays when the later one fails, and a `signal` only leaves its images
   * out. Then this resolves.
   */
  async load(source: Source, options: LoadOptions = {}): Promise<Info> {
    const { name, signal } = options;
    this.#alive();
    signal?.throwIfAborted();
    const files = new Kept(toFiles(source, name));
    this.#load += 1;
    const turn = this.#load;
    const current = () => {
      this.#alive();
      signal?.throwIfAborted();
      return turn === this.#load;
    };
    this.#importing?.abort();
    const importing = new AbortController();
    this.#importing = importing;
    const stop = AbortSignal.any([importing.signal, ...(signal ? [signal] : [])]);
    try {
      await convert(files, this.#importers, stop);
    } catch (e) {
      if (!current()) throw overtaken();
      throw e;
    }
    if (!current()) throw overtaken();
    return decoding(async (decoder) => {
      const late = (e: unknown) => {
        if (!current()) throw overtaken();
        throw e;
      };
      const model = await this.#prepare(files, decoder, stop).catch(late);
      const stored = this.#call(() => imagesOf(model));
      const puts: Put[] = [];
      const whole =
        options.waitForImages &&
        (await this.#decode(stored, files, decoder, {
          quit: stop,
          wanted: () => !stop.aborted,
          take: (put) => puts.push(put),
        }).catch(late));
      // The context may never come back, so this does not wait for it alone.
      await until(stop, Promise.resolve(this.#lost?.promise)).catch(() => {});
      if (this.#ended || signal?.aborted || turn !== this.#load) {
        for (const put of puts) put();
        if (!broken) model.free();
        current();
        throw overtaken();
      }
      const info = this.#shows(model, files, options, puts);
      if (this.#importing === importing) this.#importing = undefined;
      const images =
        whole ||
        (await this.#showImages(stored, files, decoder, signal).catch((e: unknown) => {
          if (e instanceof DOMException) return [];
          throw this.#failed(e);
        }));
      this.#alive();
      if (turn !== this.#load && files !== this.#shown) throw overtaken();
      this.#info = { ...info, images, ...this.#read(files) };
      return this.#info;
    }, stop);
  }

  #shows(model: Model, files: Kept, options: LoadOptions, puts: readonly Put[]): Info {
    const { keep = false, autoplay = true } = options;
    try {
      const before = keep && this.#info ? this.#core.view() : undefined;
      const name = this.#animations[this.#animation]?.name;
      this.#show(model, puts, files);
      this.#whole = options.waitForImages ?? false;
      if (before) this.#core.set_view(before);

      const core = this.#core;
      this.#animations = core.animations().map((name, i) => ({ name, duration: core.duration(i) }));
      const same = before ? this.#animations.findIndex((a) => a.name === name) : -1;
      this.#animation = Math.max(0, same);
      this.#time = this.#within(options.time ?? (same < 0 ? 0 : this.#time));
      if (!before) this.#playing = autoplay;
      this.#playing &&= this.#animations.length > 0;
      const info = this.#describe(files);
      this.#info = info;
      this.#pose();
      this.#alive();
      const camera = options.camera ?? (before ? undefined : this.#camera);
      if (camera || !before) this.#aim(core, camera);
      this.dispatchEvent(new Event("play"));
      this.#alive();
      return info;
    } catch (e) {
      throw this.#failed(e);
    }
  }

  /** For `miru3d/edit` only */
  get [HOST](): Host | undefined {
    return this.#host;
  }
  #hostOf(files: Kept): Host {
    const viewer = this;
    return {
      run: (work) => this.#call(work),
      files,
      get ready() {
        return viewer.#host === this && viewer.#built && !viewer.#lost && !viewer.#ended;
      },
      pose: () => this.#pose(),
      requestRender: () => this.requestRender(),
      onRebuilt: undefined,
    };
  }

  /** What is shown now. `images` has everything once `load` is done. */
  get info(): Info | undefined {
    return this.#info;
  }

  get animations(): readonly Animation[] {
    return this.#animations;
  }
  /** The index of the chosen animation */
  get animation(): number {
    return this.#animation;
  }
  get playing(): boolean {
    return this.#playing;
  }
  /** In seconds, from the start of the animation */
  get time(): number {
    return this.#time;
  }
  /** Plays the chosen animation, or another one from its start. It repeats until `pause`. */
  play(animation?: string | number): void {
    const i =
      typeof animation === "string"
        ? this.#animations.findIndex((a) => a.name === animation)
        : (animation ?? this.#animation);
    if (this.#ended || !this.#animations[i]) return;
    if (animation !== undefined) this.#time = 0;
    this.#animation = i;
    this.#playing = true;
    this.#last = undefined;
    this.#pose();
    this.dispatchEvent(new Event("play"));
  }
  pause(): void {
    if (this.#ended) return;
    this.#playing = false;
    this.dispatchEvent(new Event("play"));
  }
  /** Goes to a time in seconds, playing or not. */
  seek(time: number): void {
    if (this.#ended) return;
    this.#time = this.#within(time);
    this.#pose();
    this.dispatchEvent(new Event("time"));
  }
  /** The moment of the chosen animation that is closest to a time */
  #within(time: number): number {
    const { duration = 0 } = this.#animations[this.#animation] ?? {};
    return Math.min(duration, Math.max(0, time));
  }

  resize(width: number, height: number): void {
    if (this.#ended) return;
    this.#resize(width, height);
    // Changing the size clears the canvas, so draw at once.
    this.render();
  }
  #resize(width: number, height: number): void {
    const [w, h] = [Math.max(1, Math.round(width)), Math.max(1, Math.round(height))];
    if (this.canvas.width !== w) this.canvas.width = w;
    if (this.canvas.height !== h) this.canvas.height = h;
    this.#run((core) => core.resize(w, h));
  }

  fit(): void {
    this.#run((core) => this.#aim(core));
    this.requestRender();
  }
  /** Turns the camera around the model, in radians, as far as the `controls` allow. */
  rotate(yaw: number, pitch: number): void {
    this.#run((core) => {
      const [around = 0, above = 0] = core.view();
      const { yaw: sides, pitch: heights } = this.#limits;
      core.rotate(allowedTurn(sides, around, yaw), allowedTurn(heights, above, pitch));
    });
    this.requestRender();
  }
  /** Moves the camera sideways, unless the `controls` say no. 1 is the height of the view. */
  pan(right: number, up: number): void {
    if (this.#limits.pan === false) return;
    this.#run((core) => core.pan(right, up));
    this.requestRender();
  }
  /** Multiplies the distance to the model, as far as the `controls` allow. */
  zoom(factor: number): void {
    this.#run((core) => {
      const now = distanceOf(core) / this.#distance;
      const { zoom } = this.#limits;
      core.zoom(zoom ? between(zoom, now, now * factor) / now : factor);
    });
    this.requestRender();
  }
  /** Puts the camera at a place, or to a side of the model from where all of it is in view. */
  setCamera(camera: CameraState | Direction): void {
    this.#run((core) => this.#aim(core, camera));
    this.requestRender();
  }
  /** Without a camera, the whole model is in view, from the same side as before. */
  #aim(core: WebViewer, camera?: CameraState | Direction): void {
    if (camera) look(core, camera);
    else core.fit();
    this.#distance = distanceOf(core);
  }
  get camera(): CameraState {
    const c = this.#ended ? [] : this.#call((core) => [...core.camera()]);
    const [fov = 0, near = 0, far = 0] = c.slice(6);
    return { eye: c.slice(0, 3), target: c.slice(3, 6), fov, near, far };
  }
  /** 0xRRGGBB, or transparent without an argument */
  setBackground(color?: number): void {
    this.#background = color;
    this.#run((core) => core.set_background(color));
    this.requestRender();
  }
  /** Changes what the model is lit by. What is left out gets its default, not what it was before. */
  setLights(lights?: Lights): void {
    this.#lights = lights;
    this.#run((core) => core.set_lights(numbersOf(lights, core.has_room())));
    this.requestRender();
  }
  /**
   * Puts a room or an image of a place around the model, which lights it and is mirrored by it, and
   * is not seen itself. Without an argument, takes it away. With one, the sky and the ground of
   * `lights` shine only when they are given, and not on metal; the suns and the shadows stay. A GPU
   * that cannot draw it shows the model as without one.
   *
   * A room is there at once, though a failure comes through the promise for it too. With an `image`,
   * it is there when the promise resolves. When the image cannot be read, this rejects with a
   * `ViewerError` and the light before stays. When this is called again before, the later call wins,
   * and this one resolves without doing anything, unlike `load`.
   */
  async setEnvironment(environment?: Environment): Promise<void> {
    const call = ++this.#environmentCalls;
    let picture: (Picture & { intensity: number }) | undefined;
    if (environment?.image !== undefined) {
      const { image, intensity = 1 } = environment;
      try {
        picture = { ...(await this.#picturedBy(image)), intensity };
      } catch (e) {
        if (this.#ended) return;
        throw e;
      }
      if (call !== this.#environmentCalls) return;
    }
    this.#environment = environment;
    this.#picture = picture;
    if (this.#lost) return;
    this.#run((core) => this.#surround(core));
    this.requestRender();
  }
  async #picturedBy(image: NonNullable<Environment["image"]>): Promise<Picture> {
    const { pictureOf } = await import("./hdr.ts").catch((e: unknown) => {
      throw new ViewerError("part", String(e));
    });
    const picture = await pictureOf(image, this.#stop.signal).catch((e: unknown) => {
      throw ViewerError.from(e);
    });
    const { width, height } = picture;
    // Nothing is known while the context is lost.
    const most = this.#gl.getParameter(this.#gl.MAX_TEXTURE_SIZE) ?? Number.POSITIVE_INFINITY;
    if (width > most || height > most) {
      const size = `${width} × ${height}`;
      throw new ViewerError("too-large", `the .hdr file is ${size}, and the GPU takes ${most}`);
    }
    return picture;
  }
  #surround(core: WebViewer): void {
    const picture = this.#picture;
    const around = picture
      ? core.set_picture(picture.width, picture.height, picture.rgbe, picture.intensity)
      : core.set_room(roomNumbers(this.#environment));
    core.set_lights(numbersOf(this.#lights, around));
  }
  /**
   * Shadows of the first sun, on the model itself and on a floor. Without an argument, removes them.
   * Points, lines, splats and what is more than half see-through by its alpha throw none. Glass does.
   */
  setShadows(shadows?: Shadows): void {
    this.#shadows = shadows;
    if (this.#lost) return;
    this.#run((core) => core.set_shadows(shadowNumbers(shadows)));
    this.requestRender();
  }
  /**
   * Whether there are shadows: not before they were asked for, not without a sun, and not on a GPU
   * that cannot draw them. There, the model is shown without. Some GPUs fail only at the first frame
   * of a model, so this is certain after `render`.
   */
  get castsShadows(): boolean {
    return !this.#ended && !this.#lost && this.#call((core) => core.has_shadows());
  }
  /**
   * How the light on the model becomes colors, with the numbers of three.js. Without an argument, what
   * is brighter than white is cut off. It is for everything with a material, also when that takes no
   * light. The background, the grid, the shadow on the floor and splats stay as they are.
   */
  setToneMapping(toneMapping?: ToneMapping): void {
    this.#toneMapping = toneMapping;
    this.#run((core) => core.set_tone_mapping(...toneNumbers(toneMapping)));
    this.requestRender();
  }
  /** Lines on the floor. Without an argument, removes them. */
  setGrid(grid?: Grid): void {
    this.#grid = grid;
    if (this.#lost) return;
    const { size, divisions, at = [0, 0, 0] } = grid ?? { size: 0, divisions: 0 };
    const { center = 0x444444, line = 0x888888, opacity = 1 } = grid ?? {};
    this.#run((core) =>
      core.set_grid(size, divisions, new Float32Array(at), center, line, opacity),
    );
    this.requestRender();
  }

  render(): void {
    this.#draw(false);
  }
  /** With `exact`, splats are in order at once. Otherwise that can take a few frames. */
  #draw(exact: boolean): void {
    cancelAnimationFrame(this.#frame);
    this.#frame = 0;
    if (this.#lost || this.#gl.isContextLost()) {
      if (this.#playing) this.requestRender();
      return;
    }
    this.#run((core) => {
      core.render(false);
      if (this.#splats) {
        const matrices = core.matrices();
        const at = {
          view: matrices.subarray(0, 16),
          projection: matrices.subarray(16),
          places: core.splat_places(),
          eye: this.camera.eye,
        };
        this.#splats.draw(at, exact, () => core.render(true));
      }
      this.dispatchEvent(new Event("render"));
    });
    if (this.#playing) this.requestRender();
  }
  requestRender(): void {
    if (this.#ended) return;
    this.#frame ||= requestAnimationFrame((now) => {
      this.#step(now);
      this.render();
    });
  }

  /** A still image as a data URL, optionally in another size. */
  toDataURL(options: { width?: number; height?: number; type?: string } = {}): string {
    const { width, height, type = "image/png" } = options;
    this.#alive();
    const [w, h] = [this.canvas.width, this.canvas.height];
    if (width && height) this.#resize(width, height);
    try {
      this.#draw(true);
      return this.canvas.toDataURL(type);
    } finally {
      if (width && height) this.resize(w, h);
    }
  }
  /** What the canvas shows, as a file */
  async toBlob(type = "image/png"): Promise<Blob> {
    this.#alive();
    const { promise, resolve, reject } = Promise.withResolvers<Blob>();
    this.#draw(true);
    this.canvas.toBlob((blob) => {
      if (blob) resolve(blob);
      else reject(new ViewerError("gpu", "the image could not be made"));
    }, type);
    return promise;
  }

  get disposed(): boolean {
    return this.#ended instanceof DOMException;
  }
  /**
   * Gives back the memory and the GPU. After this, `load`, `toBlob` and `toDataURL` fail with an
   * `InvalidStateError`, and everything else does nothing.
   */
  dispose(): void {
    if (this.disposed) return;
    this.#load += 1;
    this.#importing?.abort();
    this.#playing = false;
    this.#stop.abort();
    this.#observer?.disconnect();
    cancelAnimationFrame(this.#frame);
    this.#splats?.dispose();
    this.#splats = undefined;
    this.#run((core) => {
      core.dispose();
      core.free();
    });
    this.#shown = undefined;
    this.#host = undefined;
    this.#built = false;
    this.#animations = [];
    this.#ended = new DOMException("the viewer was disposed", "InvalidStateError");
  }

  #create(): WebViewer {
    try {
      const core = new WebViewer(this.#gl);
      core.set_background(this.#background);
      if (this.#lights || this.#environment) this.#surround(core);
      if (this.#shadows) core.set_shadows(shadowNumbers(this.#shadows));
      core.set_tone_mapping(...toneNumbers(this.#toneMapping));
      return core;
    } catch (e) {
      throw this.#failed(e);
    }
  }
  #call<T>(work: (core: WebViewer) => T): T {
    try {
      return work(this.#core);
    } catch (e) {
      throw e instanceof WebAssembly.RuntimeError ? this.#failed(e) : e;
    }
  }
  #alive(): void {
    if (this.#ended) {
      throw this.#ended;
    }
  }

  /** Reads everything that has to be there before the shape can be shown. */
  async #prepare(files: Kept, decoder: Decoder | undefined, stop: AbortSignal): Promise<Model> {
    // A file that never comes must not keep the load from ending.
    const main = await until(stop, files.read());
    this.#alive();
    if (!main) throw new ViewerError("read", "the file cannot be read");
    let loader: Loader | undefined;
    try {
      loader = new Loader(main);
      const names = loader.needs();
      const found = await until(stop, Promise.all(names.map((name) => files.read(name))));
      this.#alive();
      found.forEach((bytes, i) => {
        const name = names[i];
        if (bytes && name !== undefined) loader?.provide(name, bytes);
      });
      if (found.includes(undefined)) {
        const missing = names.filter((_, i) => !found[i]);
        const moved = files.noted("redirected");
        const why = moved.length ? `; redirected: ${moved.join(", ")}` : "";
        throw new ViewerError("missing", missing.join(", ") + why, missing);
      }
      if (loader.draco_count()) await this.#decodeShapes(loader, decoder ?? lacks("Draco"));
      if (loader.uses("KHR_texture_basisu")) await (decoder ?? lacks("KTX2")).readyForKtx2();
      this.#alive();
      if (loader.has_splats()) {
        Layer ??= (
          await (parts.splats ?? lacks("Gaussian splats"))().catch((e: unknown) => {
            throw new ViewerError("part", String(e));
          })
        ).SplatLayer;
        this.#alive();
      }
      // This takes the loader, also when it fails.
      const done = loader;
      loader = undefined;
      return done.finish();
    } catch (e) {
      try {
        throw e instanceof DOMException ? e : this.#failed(e);
      } finally {
        if (!broken) loader?.free();
      }
    }
  }

  async #decodeShapes(loader: Loader, decoder: Decoder): Promise<void> {
    const left = new Array(loader.draco_count()).keys();
    let over = false;
    const work = async () => {
      for (const job of left) {
        const data = loader.draco_data(job) as Uint8Array<ArrayBuffer>;
        if (!data.length) continue;
        const attributes = loader.draco_attributes(job);
        const mesh = await decoder.draco(data, attributes);
        // After a failure the loader is gone.
        if (over) return;
        this.#alive();
        loader.provide_draco(job, mesh.indices, mesh.points, mesh.values);
      }
    };
    try {
      // Two for each worker, so that none waits for this thread
      await Promise.all(Array.from({ length: 2 * decoder.most }, work));
    } finally {
      over = true;
    }
  }

  #failed(e: unknown): ViewerError {
    if (this.disposed) throw this.#ended;
    const error = ViewerError.from(e);
    if (error.code !== "crashed" || this.#ended) return error;
    this.#ended = error;
    this.#host = undefined;
    this.#load += 1;
    this.#importing?.abort();
    this.#playing = false;
    this.#built = false;
    this.#stop.abort();
    this.#observer?.disconnect();
    cancelAnimationFrame(this.#frame);
    if (!broken) {
      broken = error;
      crashes.dispatchEvent(new Event("crash"));
      crashes.dispatchEvent(new Event("told"));
    }
    return error;
  }
  #run(work: (core: WebViewer) => void): void {
    if (this.#ended) return;
    try {
      work(this.#core);
    } catch (e) {
      const error = this.#failed(e);
      if (error.code !== "crashed") throw e;
      this.dispatchEvent(new CustomEvent("error", { detail: error }));
    }
  }

  /** `puts` are the images that are there already. */
  #show(model: Model, puts: readonly Put[], files?: Kept): void {
    const core = this.#core;
    let left = puts;
    try {
      core.show(model);
      left = [];
      for (const put of puts) put(core);
      this.#built = true;
      if (files) {
        this.#imageWait.abort();
        this.#imageWait = new AbortController();
        this.#shown = files;
        this.#host = this.#hostOf(files);
      }
      this.#splats?.dispose();
      this.#splats = undefined;
      if (!core.counts()[5] || !Layer) return;
      const all = core.take_splats();
      const splats = {
        ...{ data: all.data(), shine: all.shine() },
        ...{ degree: all.degree(), linear: all.linear() },
      };
      all.free();
      const parts = core.splat_places().length / 16;
      this.#splats = new Layer(this.#gl, splats, parts, () => this.requestRender());
    } catch (e) {
      for (const put of left) put();
      throw this.#failed(e);
    }
  }

  /** Shows each image as soon as it is decoded. */
  #showImages(
    images: readonly Stored[],
    files: Kept,
    decoder: Decoder | undefined,
    signal?: AbortSignal,
  ): Promise<ImageInfo[]> {
    const core = this.#core;
    this.requestRender();
    // While the context is lost, or after it came back, this core has nothing to draw into.
    const wanted = () =>
      files === this.#shown && core === this.#core && !this.#ended && !signal?.aborted;
    const shown = [this.#stop.signal, this.#imageWait.signal];
    return this.#decode(images, files, decoder, {
      quit: AbortSignal.any([...shown, ...(signal ? [signal] : [])]),
      wanted,
      usable: () => wanted() && !this.#lost,
      take: (put) => {
        put(this.#lost ? undefined : core);
        this.requestRender();
      },
    });
  }

  async #decode(
    images: readonly Stored[],
    files: Kept,
    decoder: Decoder | undefined,
    { quit, wanted, usable = wanted, take }: Decoding,
  ): Promise<ImageInfo[]> {
    const out: ImageInfo[] = [];
    const max = this.#gl.getParameter(this.#gl.MAX_TEXTURE_SIZE) ?? 4096;

    // Four images of the largest size at once would be 8 GB of pixels.
    let large = Promise.resolve();
    const one = async (i: number, stored: Stored): Promise<ImageInfo> => {
      const { name, file, mime, bytes: own } = stored;
      // So that the file can go as soon as its image is decoded.
      stored.bytes = undefined;
      const info = { name, type: "", width: 0, height: 0 };
      const turn = Promise.withResolvers<void>();
      try {
        const bytes = own ?? (await until(quit, files.read(file)));
        if (!bytes) return { ...info, state: "missing" };
        // A TGA says nothing at its start.
        const tga = /\.tga$/i.test(file) || mime === "image/x-tga";
        info.type = imageType(bytes) || (tga ? "tga" : "");
        const usual = /^(png|jpeg|gif|ktx2|tga)$/.test(info.type);
        const pixels = usual
          ? pixelsOf(bytes, info.type)
          : (await import("./image-size.ts")).pixelsOfOther(bytes, info.type);
        if (pixels > MAX_PIXELS) return { ...info, state: "broken" };
        const before = large;
        if (pixels > MAX_PIXELS / 8) large = turn.promise;
        if (pixels > MAX_PIXELS / 8) await before;
        if (!usable()) return { ...info, state: "missing" };
        let put: Put;
        if (info.type === "ktx2") {
          const image = await (decoder ?? lacks("KTX2")).ktx2(bytes, max);
          [info.width, info.height] = [image.width, image.height];
          put = (core) => core?.upload_pixels(i, ...image.at, image.pixels);
        } else {
          const tga = info.type === "tga" ? await import("./tga.ts") : undefined;
          if (!usable()) return { ...info, state: "missing" };
          const data = tga ? tga.readTga(bytes) : new Blob([bytes]);
          const image = await decodeImage(data, max);
          [info.width, info.height] = [image.width, image.height];
          put = (core) => {
            try {
              core?.upload_bitmap(i, image.bitmap);
            } finally {
              image.bitmap.close();
            }
          };
        }
        if (!wanted()) {
          put();
          return { ...info, state: "missing" };
        }
        take(put);
        return { ...info, state: "shown" };
      } catch (e) {
        if (e instanceof WebAssembly.RuntimeError) throw this.#failed(e);
        return { ...info, state: wanted() ? "broken" : "missing" };
      } finally {
        turn.resolve();
      }
    };
    const left = images.entries();
    const work = async () => {
      while (wanted()) {
        const { value } = left.next();
        if (!value) return;
        out[value[0]] = await one(...value);
      }
    };
    await Promise.all(Array.from({ length: AT_ONCE }, work));
    const none = { type: "", width: 0, height: 0, state: "missing" } as const;
    return images.map(({ name }, i) => out[i] ?? { name, ...none });
  }

  /** What there is to say about the files. The images can still change it. */
  #read(files: Kept) {
    const { size, count, missing, about } = files;
    return {
      ...{ size, files: count, missing: [...missing] },
      redirected: files.noted("redirected"),
      elsewhere: [...files.noted("elsewhere"), ...(about?.elsewhere ?? [])],
    };
  }

  #describe(files: Kept): Info {
    const core = this.#core;
    const { about } = files;
    const [points = 0, lines = 0, triangles = 0, meshes = 0, bones = 0, splats = 0] = core.counts();
    const [x = 0, y = 0, z = 0, X = 0, Y = 0, Z = 0] = core.bounds();
    return {
      format: about?.format ?? core.format(),
      unit: about?.unit ?? true,
      ...{ min: [x, y, z], max: [X, Y, Z] },
      ...{ points, splats, lines, triangles, meshes, bones },
      ...this.#read(files),
      materials: core.materials().map((name, i) => ({ name, textured: core.material_textured(i) })),
      images: [],
      ignored: [...(about?.skipped ?? []), ...core.ignored()],
    };
  }

  /** Puts the model in the pose of the current time. */
  #pose(): void {
    if (this.#lost) return;
    const has = this.#animations.length > 0;
    this.#run((core) => core.animate(has ? this.#animation : undefined, this.#time));
    this.requestRender();
  }

  #step(now: number): void {
    const { duration = 0 } = this.#animations[this.#animation] ?? {};
    if (!this.#playing || this.#lost) {
      this.#last = undefined;
      return;
    }
    // After a pause of the page, go on from where it was.
    const passed = Math.min(0.25, (now - (this.#last ?? now)) / 1000);
    this.#last = now;
    if (!passed || !duration) return;
    this.#time = (this.#time + passed) % duration;
    this.#run((core) => core.animate(this.#animation, this.#time));
    this.dispatchEvent(new Event("time"));
  }

  async #onRestored(): Promise<void> {
    if (this.#ended) return;
    // Everything on the GPU is gone. Build it again from the files, with the same view.
    const old = this.#core;
    const [view, camera] = [old.view(), old.camera()];
    this.#splats?.dispose();
    this.#splats = undefined;
    this.#core = this.#create();
    this.#built = false;
    old.free();
    const files = this.#shown;
    const over = this.#lost;
    this.#lost = undefined;
    this.#core.resize(this.canvas.width, this.canvas.height);
    this.#core.set_camera(camera);
    this.setGrid(this.#grid);
    over?.resolve();
    if (this.#ended) return;
    if (files) {
      const core = this.#core;
      const done = await decoding(async (decoder) => {
        const model = await this.#prepare(files, decoder, this.#stop.signal);
        const stored = this.#call(() => imagesOf(model));
        const puts: Put[] = [];
        // Not when another model was shown, or the context was lost again.
        const wanted = () =>
          !this.#ended && files === this.#shown && core === this.#core && !this.#lost;
        const whole = this.#whole && wanted();
        if (whole) {
          const quit = AbortSignal.any([this.#stop.signal, this.#imageWait.signal]);
          const take = (put: Put) => puts.push(put);
          await this.#decode(stored, files, decoder, { quit, wanted, take });
        }
        if (!wanted()) {
          for (const put of puts) put();
          if (!broken) model.free();
          return false;
        }
        this.#show(model, puts);
        core.set_view(view);
        core.set_camera(camera);
        this.#host?.onRebuilt?.();
        this.#pose();
        if (this.#ended) return false;
        if (!whole) await this.#showImages(stored, files, decoder);
        return true;
      });
      if (!done || this.#ended) return;
    }
    this.requestRender();
    this.dispatchEvent(new Event("restored"));
  }
}

function look(core: WebViewer, camera: CameraState | Direction): void {
  if (!("eye" in camera)) {
    core.set_view(new Float32Array([camera.yaw, camera.pitch, ...core.view().slice(2)]));
    core.fit();
    return;
  }
  const { eye, target, fov, near, far } = camera;
  const [x = 0, y = 0, z = 0] = eye.map((v, i) => v - (target[i] ?? 0));
  const distance = Math.hypot(x, y, z);
  if (distance) {
    const view = [Math.atan2(x, z), Math.asin(y / distance), distance, ...target];
    core.set_view(new Float32Array(view));
  }
  core.set_camera(new Float32Array([...eye, ...target, fov, near, far]));
}

function allowedTurn(
  limits: readonly [number, number] | undefined,
  now: number,
  by: number,
): number {
  if (!limits) return by;
  const [min, max] = limits;
  const at = sameSideNear((min + max) / 2, now);
  return between(limits, at, at + by) - at;
}

/** `next`, as far as the limits allow. Out of them already, it can only come back. */
function between([min, max]: readonly [number, number], now: number, next: number): number {
  return Math.min(Math.max(max, now), Math.max(Math.min(min, now), next));
}

/** From the camera to what it turns around */
const distanceOf = (core: WebViewer) => core.view()[2] || 1;

/** Takes the bytes of the images out of the model. */
function imagesOf(model: Model): Stored[] {
  return model.images().map((name, i) => {
    const file = model.image_file(i);
    const image = { name: name || file || `#${i + 1}`, mime: model.image_mime(i), file };
    return file ? image : { ...image, bytes: model.take_image(i) as Uint8Array<ArrayBuffer> };
  });
}

/** The angle `now`, whole turns away, so that it is the closest to `middle` */
function sameSideNear(middle: number, now: number): number {
  const turn = 2 * Math.PI;
  return Number.isFinite(middle) ? now + Math.round((middle - now) / turn) * turn : now;
}

function linear({ color, intensity }: Light = {}, usual = 1, white = 0xffffff): number[] {
  return [16, 8, 0].map((bit) => {
    const c = (((color ?? white) >> bit) & 255) / 255;
    return (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4) * (intensity ?? usual);
  });
}
function numbersOf(lights: Lights = {}, room = false): Float32Array {
  const { sky, ground, suns = [{ from: [3, 5, 4] }] } = lights;
  return new Float32Array([
    ...linear(sky, sky || !room ? 2.4 : 0),
    ...linear(ground, ground || !room ? 2.4 : 0, 0xd8cfc0),
    ...suns.flatMap((sun) => [...linear(sun, 0.8), ...sun.from]),
  ]);
}
/** Soft light from above and from the sides, about as bright as the sky and the ground */
const DEFAULT_PANELS: readonly Panel[] = [
  { at: [0, 6, 0], size: [5, 5], intensity: 2.7 },
  { at: [-6, 2.5, 3], size: [2, 5], intensity: 3 },
  { at: [6, 2, -2], size: [2, 4], intensity: 2 },
  { at: [2, 2, 7], size: [3, 1.5], intensity: 3 },
];
function roomNumbers(environment?: Environment): Float32Array {
  if (!environment) return new Float32Array();
  const { color = 0xa6a6a6, panels = DEFAULT_PANELS, intensity = 1 } = environment;
  const glowing = panels.flatMap((panel) => [...linear(panel), ...panel.at, ...panel.size]);
  return new Float32Array([intensity, ...linear({ color }), ...glowing]);
}
function shadowNumbers(shadows?: Shadows): Float32Array {
  if (!shadows) return new Float32Array();
  const { strength = 1, blur = 0.02, floor = {} } = shadows;
  const { y = Number.NaN, opacity = 0.25, color = 0 } = floor || {};
  return new Float32Array([strength, blur, ...(floor ? [y, opacity, color] : [])]);
}

function toneNumbers(tone?: ToneMapping): [curve: number, exposure: number] {
  return [tone ? (tone.type === "linear" ? 1 : 2) : 0, tone?.exposure ?? 1];
}

function lacks(what: string): never {
  throw new ViewerError("part", `${what}: miru3d can show this, and miru3d/glb cannot`);
}

/** Gives a decoder to `work`, and closes it afterwards or when the signal says so. */
async function decoding<T>(
  work: (decoder: Decoder | undefined) => Promise<T>,
  signal?: AbortSignal,
) {
  // Not with `using`: WebKit has no `Symbol.dispose`.
  const decoder = parts.decoder?.();
  const close = () => decoder?.close();
  signal?.addEventListener("abort", close);
  try {
    return await work(decoder);
  } finally {
    signal?.removeEventListener("abort", close);
    close();
  }
}

/** Decodes an image, and makes it smaller when the GPU does not take it as it is. */
async function decodeImage(data: Blob | ImageData, max: number) {
  const options = { premultiplyAlpha: "none", colorSpaceConversion: "none" } as const;
  const bitmap = await createImageBitmap(data, options);
  const { width, height } = bitmap;
  const factor = max / Math.max(width, height);
  if (factor >= 1) return { bitmap, width, height };
  try {
    const smaller = await createImageBitmap(bitmap, {
      ...options,
      resizeWidth: Math.max(1, Math.floor(width * factor)),
      resizeHeight: Math.max(1, Math.floor(height * factor)),
    });
    return { bitmap: smaller, width, height };
  } finally {
    bitmap.close();
  }
}
