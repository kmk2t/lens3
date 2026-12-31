import { type Kept, ViewerError } from "./files.ts";
import { detect, type Format, type Importable } from "./format.ts";

/**
 * What reads a format other than glTF: the default export of `lens3/importers/…`. Its worker, with
 * the WASM, is fetched with the first file that needs it.
 */
export interface Importer {
  /**
   * What it reads. lens3 has nothing for `blend`: only Blender can read that, so it is for apps
   * that can run it.
   */
  readonly formats: readonly (Importable | "blend")[];
  /** A new worker for one file. The viewer ends it. */
  start(): Worker;
}

/** What another format can have that is not shown */
export type Skipped =
  | "animations"
  | "bump-maps"
  | "caches"
  | "constraints"
  | "curves"
  | "face-colors"
  /** How many surfaces could not be read */
  | `faces:${number}`
  | "hidden"
  | "images"
  | "instances"
  | "intensity"
  | "lights"
  | "lines"
  | "lods"
  | "materials"
  | "morph-steps"
  | "occlusion-maps"
  | "opacity-maps"
  | "parts"
  | "roughness-maps"
  | "skins"
  | "splats"
  | "subdivision"
  | "texture-layers"
  | "uv-sets"
  | "vertex-colors";

export type ToWorker = { name: string; bytes: Uint8Array<ArrayBuffer> | undefined };
export type FromWorker =
  | { need: string }
  | {
      glb: Uint8Array<ArrayBuffer>;
      format: string;
      unit: boolean;
      skipped: string[];
      elsewhere?: string[];
    }
  | { error: string };

/** The importers of a viewer, or what gives them when the first model needs one */
export type Importers = readonly Importer[] | (() => Promise<readonly Importer[]>);

/** Makes a GLB of the model in `files`, unless it is glTF already. Aborting stops it at once. */
export async function convert(files: Kept, from: Importers, signal: AbortSignal): Promise<void> {
  signal.throwIfAborted();
  const stopped = Promise.withResolvers<never>();
  const stop = () => stopped.reject(signal.reason);
  signal.addEventListener("abort", stop);
  try {
    // Also while the model or the importer is still being fetched
    const main = await Promise.race([files.read(), stopped.promise]);
    if (!main) throw new ViewerError("read", "the file cannot be read");
    const format = detect(files.name, main);
    if (format === "gltf") return;
    const list = typeof from === "function" ? from() : from;
    const importers = await Promise.race([list, stopped.promise]);
    const importer = importers.findLast((i) => i.formats.includes(format as Importable));
    if (!importer) throw new ViewerError("format", format ?? "", [], format);
    await run(start(importer), files, main, stopped.promise, format);
  } finally {
    signal.removeEventListener("abort", stop);
  }
}

/** A page may forbid workers, or the ones from where the importer is. */
function start(importer: Importer): Worker {
  try {
    return importer.start();
  } catch (e) {
    throw new ViewerError("part", String(e));
  }
}

/** The worker is thrown away afterwards, together with its memory. */
async function run(
  worker: Worker,
  files: Kept,
  main: Uint8Array<ArrayBuffer>,
  stopped: Promise<never>,
  format: Format | undefined,
): Promise<void> {
  const { promise, resolve, reject } = Promise.withResolvers<void>();
  const send = (message: ToWorker) => worker.postMessage(message);
  worker.onmessage = ({ data }: MessageEvent<FromWorker>) => {
    if ("need" in data) {
      const name = data.need;
      files
        .read(name)
        .then((bytes) => send({ name, bytes }))
        .catch(reject);
    } else if ("error" in data) reject(ViewerError.from(data.error, format));
    else {
      files.become(data);
      resolve();
    }
  };
  worker.onerror = (e) => {
    e.preventDefault();
    reject(new ViewerError("part", e.message || "the importer could not be loaded"));
  };
  try {
    send({ name: files.name, bytes: format === "blend" ? undefined : main });
    await Promise.race([promise, stopped]);
  } finally {
    worker.terminate();
  }
}
