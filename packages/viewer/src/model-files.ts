import { type ModelFiles, once } from "./files.ts";
import { KNOWN, MODEL } from "./format.ts";

/** A file with its path in the folder it came with, such as `car/tex/wood.png` */
export interface FileItem {
  path: string;
  file: File;
}

/** Points and caches often lie next to the model that they belong to. */
const BESIDE = /\.(abc|pcd|xyz)$/i;

/** How many files and folders of what was dropped are looked at */
const LIMIT = 20_000;

/** `undefined` when the file is gone by now */
const bytes = (file: Blob) =>
  file.arrayBuffer().then(
    (b) => new Uint8Array(b),
    () => undefined,
  );
const plain = (path: string) => path.normalize("NFC").replaceAll("\\", "/").toLowerCase();
const base = (path: string) => plain(path).split("/").at(-1);
const depth = (path: string) => path.split("/").length;

/** `name` as `from` refers to it: "../" and "./" are resolved. */
function resolve(from: string, name: string): string {
  const out = plain(from).split("/").slice(0, -1);
  for (const part of plain(name).split("/")) {
    if (part === "..") out.pop();
    else if (part !== "." && part) out.push(part);
  }
  return out.join("/");
}

const toItems = (files: Iterable<File | FileItem>): FileItem[] =>
  Array.from(files, (file) =>
    file instanceof File ? { path: file.webkitRelativePath || file.name, file } : file,
  );

/**
 * Files and folders that were dropped, with their paths. `dataTransfer.files` has no folders. Call
 * it during the event, before anything is awaited: the browser empties the list after that.
 */
export async function filesFromDrop(data: DataTransfer): Promise<FileItem[]> {
  const entries = Array.from(data.items, (i) => i.webkitGetAsEntry()).filter((e) => e !== null);
  const plainFiles = toItems(data.files);
  const out: FileItem[] = [];
  // It gets longer while it is gone through.
  for (const entry of entries) {
    const path = entry.fullPath.replace(/^\//, "");
    if (entry instanceof FileSystemFileEntry) {
      const file = await new Promise<File>((ok, no) => {
        entry.file(ok, no);
      }).catch(() => undefined);
      if (file) out.push({ path, file });
    } else if (entry instanceof FileSystemDirectoryEntry) {
      const reader = entry.createReader();
      // The reader gives them in portions, and an empty one at the end.
      while (entries.length < LIMIT) {
        const part = await new Promise<FileSystemEntry[]>((ok) =>
          reader.readEntries(ok, () => ok([])),
        );
        if (!part.length) break;
        entries.push(...part.slice(0, LIMIT - entries.length));
      }
    }
  }
  // WebKit may have entries that give no file.
  return out.length ? out : plainFiles;
}

/** The model among files: the first one in the topmost folder. `undefined` when none is a model. */
export function findModel(files: Iterable<File | FileItem>): FileItem | undefined {
  const items = toItems(files);
  const top = (kind: RegExp, not?: RegExp) =>
    items
      .filter((i) => kind.test(i.path) && !not?.test(i.path))
      .sort((a, b) => depth(a.path) - depth(b.path))
      .at(0);
  return top(MODEL, BESIDE) ?? top(MODEL) ?? top(KNOWN);
}

/**
 * Reads the files that a model at `from` refers to. By the file name alone when the folders do not
 * match, which is noted.
 */
function reader(items: readonly FileItem[], from: string) {
  const [paths, names] = [new Map<string, File>(), new Map<string | undefined, File>()];
  // The first one of a name wins.
  for (const { path, file } of items.toReversed()) {
    paths.set(plain(path), file);
    names.set(base(path), file);
  }
  const at = (name: string) => paths.get(resolve(from, name));
  const read = once((file: File) => bytes(file));
  return {
    async read(name: string) {
      const file = at(name) ?? names.get(base(name));
      return file && read(file);
    },
    note: (name: string) =>
      !at(name) && names.has(base(name)) ? ("elsewhere" as const) : undefined,
  };
}

const MADE_OF = Symbol();
type Made = ModelFiles & { [MADE_OF]?: { main: FileItem | undefined; items: FileItem[] } };

function made(main: FileItem | undefined, items: FileItem[], name: string): ModelFiles {
  const others = main && reader(items, main.path);
  const model: Made = {
    name,
    [MADE_OF]: { main, items },
    async read(name) {
      return name === undefined ? main && bytes(main.file) : others?.read(name);
    },
    note: (name) => others?.note(name),
  };
  return model;
}

/**
 * A model and the files next to it, from what a user chose or dropped. The model is `main` (a path
 * or the name of a file) or, without it, what `findModel` gives. The other files are found by the
 * names that the model has for them, whatever the case of the letters. When `main` is not among
 * the files, nothing can be read, and `load` fails with `read`.
 */
export function modelFiles(
  files: Iterable<File | FileItem>,
  options: { main?: string } = {},
): ModelFiles {
  const items = toItems(files);
  const { main: wanted } = options;
  const main =
    wanted === undefined
      ? (findModel(items) ?? items[0])
      : (items.find((i) => plain(i.path) === plain(wanted)) ??
        // A path that is nowhere is not another file of that name.
        (wanted.includes("/") ? undefined : items.find((i) => base(i.path) === plain(wanted))));
  return made(main, items, main?.file.name ?? wanted ?? "");
}

/** The same model with more files to look in, for the ones that were missing */
export function withFiles(model: ModelFiles, more: Iterable<File | FileItem>): ModelFiles {
  const added = toItems(more);
  const of = (model as Made)[MADE_OF];
  if (of) return made(of.main, [...of.items, ...added], model.name);
  const others = reader(added, "");
  const own = new Set<string>();
  return {
    name: model.name,
    async read(name) {
      const found = await model.read(name);
      if (name === undefined) return found;
      if (found) own.add(name);
      return found ?? others.read(name);
    },
    note: (name) => (own.has(name) ? undefined : others.note(name)) ?? model.note?.(name),
  };
}
