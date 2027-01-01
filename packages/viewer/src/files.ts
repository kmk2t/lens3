import type { Format } from "./format.ts";
import { type FileItem, modelFiles } from "./model-files.ts";

/** A model and the files it refers to. */
export interface ModelFiles {
  name: string;
  /** Without a name, reads the model itself. `undefined` means that there is no such file. */
  read(name?: string): Promise<Uint8Array<ArrayBuffer> | undefined>;
  /** Asked after a file was read. Without it, every file was where the model says. */
  note?(name: string): Note | undefined;
}

/**
 * - `elsewhere`  the file was in another place than the model says, and only its name is the same
 * - `redirected` the server has it at another address. That is not followed, so the file is missing.
 */
export type Note = "elsewhere" | "redirected";

/**
 * What `load` takes: a URL, the bytes of a file, files that a user chose or dropped, or a
 * `ModelFiles`. Bytes and a `Blob` have no name, and some formats are known by their name only: give
 * it as `name` in the options of `load`.
 */
export type Source =
  | string
  | URL
  | ArrayBuffer
  | Uint8Array<ArrayBuffer>
  | Blob
  | FileList
  | readonly (File | FileItem)[]
  | ModelFiles;

/**
 * Why a model cannot be shown, or the image of an environment:
 * - `truncated` the file ends before its data does
 * - `format`    this is not glTF, and there is no importer for it; `format` says what it is, if known
 * - `version`   glTF, but not 2.0
 * - `broken`    the contents do not hold together
 * - `empty`     there is nothing to draw in it
 * - `too-large` it takes more memory than a page can have, or the image is larger than miru3d or the GPU
 *   takes
 * - `missing`   the shape itself is in `files`, which were not found
 * - `part`      the decoder named in `message`, or what reads images, could not be loaded; trying again may help, unless it
 *   is one that `miru3d/glb` does not have
 * - `read`      the model or the image itself could not be read
 * - `gpu`       WebGL refused something
 * - `crashed`   the WASM stopped in the middle; no model opens until the page is loaded again
 */
export type ErrorCode =
  | "truncated"
  | "format"
  | "version"
  | "broken"
  | "empty"
  | "too-large"
  | "missing"
  | "part"
  | "read"
  | "gpu"
  | "crashed";

export class ViewerError extends Error {
  readonly code: ErrorCode;
  readonly files: readonly string[];
  readonly format: Format | undefined;
  constructor(code: ErrorCode, message: string, files: readonly string[] = [], format?: Format) {
    super(message);
    this.name = "ViewerError";
    this.code = code;
    this.files = files;
    this.format = format;
  }

  /** The WASM reports "code: detail". */
  static from(error: unknown, format?: Format): ViewerError {
    if (error instanceof ViewerError) return error;
    const text = error instanceof Error ? error.message : String(error);
    if (error instanceof WebAssembly.RuntimeError) return new ViewerError("crashed", text);
    const [, code, detail] = /^([a-z-]+): (.*)$/s.exec(text) ?? [];
    const known = /^(truncated|format|version|broken|empty|too-large|missing|part|read|gpu)$/.test(
      code ?? "",
    );
    if (!known || detail === undefined) return new ViewerError("broken", text, [], format);
    return new ViewerError(code as ErrorCode, detail, code === "missing" ? [detail] : [], format);
  }
}

type Bytes = Uint8Array<ArrayBuffer>;

const body = async (res: Response | undefined) =>
  res?.ok ? new Uint8Array(await res.arrayBuffer()) : undefined;

/** Reads what is behind a key only once, for as long as someone has the bytes. */
export function once<K>(read: (key: K) => Promise<Bytes | undefined>) {
  const held = new Map<K, WeakRef<Bytes> | Promise<Bytes | undefined>>();
  return async (key: K): Promise<Bytes | undefined> => {
    const old = held.get(key);
    const bytes = old instanceof WeakRef ? old.deref() : old;
    if (bytes) return bytes;
    const now = read(key).finally(() => held.delete(key));
    held.set(key, now);
    const found = await now;
    if (found) held.set(key, new WeakRef(found));
    return found;
  };
}

/**
 * Turns every kind of source into files. The files next to a URL are fetched from there. A model
 * that names a file on another server does not get it: opening a file must not call anyone.
 */
export function toFiles(source: Source, name?: string): ModelFiles {
  const files = fromSource(source);
  if (name === undefined) return files;
  return { name, read: (file) => files.read(file), note: (file) => files.note?.(file) };
}
function fromSource(source: Source): ModelFiles {
  if (source instanceof ArrayBuffer) return fromSource(new Uint8Array(source));
  if (source instanceof Uint8Array) {
    return { name: "", read: async (name) => (name === undefined ? source : undefined) };
  }
  if (source instanceof File) return modelFiles([source]);
  if (source instanceof Blob) {
    const read = async () => new Uint8Array(await source.arrayBuffer());
    return { name: "", read: async (name) => (name === undefined ? read() : undefined) };
  }
  if (typeof source !== "string" && !(source instanceof URL)) {
    return "read" in source ? source : modelFiles(source);
  }
  const base = new URL(source, location.href);
  const redirected = new Set<string>();
  const at = (name: string) => new URL(name.split("/").map(encodeURIComponent).join("/"), base);
  // The names are those of the model: a redirect would let it lead to any server.
  const beside = once(async (url: string) => {
    const res = await fetch(url, { redirect: "manual" }).catch(() => undefined);
    if (res?.type === "opaqueredirect") redirected.add(url);
    return body(res);
  });
  return {
    name: decodeURIComponent(base.pathname.split("/").at(-1) ?? ""),
    async read(name) {
      if (name === undefined) return body(await fetch(base).catch(() => undefined));
      const url = at(name);
      return url.origin === base.origin && isRelative(name) ? beside(url.href) : undefined;
    },
    note: (name) => (redirected.has(at(name).href) ? "redirected" : undefined),
  };
}

/** Not a URL of its own (`https:…`, `//host/…`) */
export const isRelative = (name: string): boolean => !/^([a-z][a-z\d+.-]+:|[\\/]{2})/i.test(name);

/** A model of another format after it was turned into a GLB */
export interface Converted {
  glb: Uint8Array<ArrayBuffer>;
  /** Of the original, such as "FBX 7.4" */
  format: string;
  unit: boolean;
  skipped: readonly string[];
  /** Files in it that are not from the folder of the model */
  elsewhere?: readonly string[];
}

/** The most that is read for one model, which is more than a page can show. The rest is missing. */
const MOST = { files: 10_000, bytes: 2 ** 32, again: 2 ** 29, atOnce: 64 };

/** Reads every file once and keeps it, to build the model again after the GPU context was lost. */
export class Kept {
  readonly #files: ModelFiles;
  readonly #read = new Map<string | undefined, Promise<Bytes | undefined>>();
  readonly #order: Promise<unknown>[] = [];
  /** What was read, by its length */
  readonly #held = new Map<number, Bytes[]>();
  /** How many bytes came again, under other names of the same files */
  #again = 0;
  /** How many bytes were compared to find that out */
  #compared = 0;
  readonly missing = new Set<string>();
  readonly notes = new Map<string, Note>();
  /** How many bytes and files the model took */
  size = 0;
  count = 0;
  /** Set when the model came in another format */
  about: Omit<Converted, "glb"> | undefined;

  constructor(files: ModelFiles) {
    this.#files = files;
  }

  get name(): string {
    return this.#files.name;
  }

  /** From now on, the model is this GLB. The files next to it stay the same. */
  become({ glb, ...about }: Converted): void {
    this.#read.set(undefined, Promise.resolve(glb));
    this.about = about;
  }

  /** The names that got this note */
  noted(note: Note): string[] {
    return [...this.notes].filter(([, n]) => n === note).map(([name]) => name);
  }

  read(name?: string): Promise<Bytes | undefined> {
    let file = this.#read.get(name);
    if (!file) {
      file = this.#fetch(name, this.#order.length < MOST.files, this.#order.at(-MOST.atOnce));
      this.#read.set(name, file);
      this.#order.push(file);
    }
    return file;
  }

  /** Two files of the same length. After too many bytes, all of them count as different. */
  #same(a: Bytes, b: Bytes): boolean {
    let i = 0;
    const end = Math.min(a.length, MOST.again - this.#compared);
    while (i < end && a[i] === b[i]) i++;
    this.#compared += i;
    return i === a.length;
  }

  async #fetch(name: string | undefined, room: boolean, before?: Promise<unknown>) {
    await before?.catch(() => {});
    const more = room && this.size < MOST.bytes && this.#again < MOST.again;
    const found = name === undefined || (more && isRelative(name));
    const file = found ? await this.#files.read(name) : undefined;
    if (name !== undefined) {
      const note = found && this.#files.note?.(name);
      if (note && note === (file ? "elsewhere" : "redirected")) this.notes.set(name, note);
      if (!file) this.missing.add(name);
    }
    if (!file) return undefined;
    // A model can have many names for one file.
    const held = this.#held.get(file.length) ?? [];
    const old = held.find((h) => h === file || this.#same(h, file));
    if (old) {
      this.#again += old.length;
      return old;
    }
    this.#held.set(file.length, [...held, file]);
    this.size += file.length;
    this.count += 1;
    return file;
  }
}
