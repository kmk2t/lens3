import { expect, test } from "vitest";
import { Kept, type ModelFiles, toFiles } from "./files.ts";
import { filesFromDrop, findModel, modelFiles, withFiles } from "./model-files.ts";

const text = (b: Uint8Array | undefined) => b && new TextDecoder().decode(b);
const item = (path: string, content = path) => ({
  path,
  file: new File([content], path.split("/").at(-1) ?? ""),
});

test("opens the model of the files, and finds the others without case or folder", async () => {
  const source = modelFiles([item("Wood.PNG"), item("box.obj")]);
  expect(source.name).toBe("box.obj");
  expect(text(await source.read())).toBe("box.obj");
  expect(text(await source.read("textures\\wood.png"))).toBe("Wood.PNG");
  expect(await source.read("other.png")).toBeUndefined();
});

test("notes a file that is not where the model says", async () => {
  const items = [item("a/x.gltf"), item("a/tex/Wood.png"), item("a/private/me.png")];
  const kept = new Kept(modelFiles(items));
  for (const name of ["tex/wood.png", "./tex/../tex/wood.png", "C:/art/me.png", "none.png"]) {
    await kept.read(name);
  }
  expect(kept.noted("elsewhere")).toEqual(["C:/art/me.png"]);
  expect([...kept.missing]).toEqual(["none.png"]);
  const own: ModelFiles = { name: "own.gltf", read: async () => undefined };
  const more = new Kept(withFiles(own, [item("me.png")]));
  await more.read("me.png");
  expect(more.noted("elsewhere")).toEqual([]);
  await more.read("art/me.png");
  expect(more.noted("elsewhere")).toEqual(["art/me.png"]);
});

const toBytes = (_: string, text: string) => new TextEncoder().encode(text);

test("reads a file once, however many names the model has for it", async () => {
  let reads = 0;
  class Counted extends File {
    override arrayBuffer() {
      reads += 1;
      return super.arrayBuffer();
    }
  }
  const self = new Counted(["o a"], "self.obj");
  const kept = new Kept(modelFiles([{ path: "self.obj", file: self }]));
  const main = await kept.read();
  for (const name of ["SELF.obj", "Self.OBJ", "a/self.obj", "b/self.obj"]) {
    expect(await kept.read(name)).toBe(main);
  }
  // Once as the model, and once as a file that it refers to
  expect(reads).toBe(2);
  expect([kept.count, kept.size]).toEqual([1, 3]);
  // All at once
  reads = 0;
  const next = new Kept(modelFiles([item("a.obj"), { path: "self.obj", file: self }]));
  await Promise.all(["SELF.obj", "Self.OBJ", "a/self.obj"].map((name) => next.read(name)));
  expect(reads).toBe(1);
});

test("stops reading when there is no end to the names", async () => {
  let reads = 0;
  const read = async (name?: string) => {
    reads += 1;
    return toBytes("", name ?? "main");
  };
  const many = new Kept({ name: "a.obj", read });
  const names = Array.from({ length: 10_100 }, (_, i) => `${i}.mtl`);
  await many.read();
  await Promise.all(names.map((name) => many.read(name)));
  expect(reads).toBe(10_000);
  expect(many.missing.size).toBe(101);

  // The same 64 MB again and again, from a server that gives them anew for every name
  const large = new Uint8Array(2 ** 26);
  reads = 0;
  const again = new Kept({
    name: "a.obj",
    read: async () => {
      reads += 1;
      return large;
    },
  });
  for (const name of names.slice(0, 50)) await again.read(name);
  expect(reads).toBe(9);
  expect([again.count, again.size, again.missing.size]).toEqual([1, large.length, 41]);
});

test("does not compare large files without end", async () => {
  // 40 files of 32 MB that differ only in the last byte: each with each is 25 GB.
  const read = async (name = "0") => {
    const file = new Uint8Array(2 ** 25);
    file[file.length - 1] = Number(name);
    return file;
  };
  const kept = new Kept({ name: "a.obj", read });
  const started = performance.now();
  for (let i = 1; i <= 40; i++) await kept.read(String(i));
  expect(kept.count).toBe(40);
  expect(performance.now() - started).toBeLessThan(4000);
});

test("files with the same size are not the same file", async () => {
  const kept = new Kept(modelFiles([item("x.obj"), item("a.mtl", "one"), item("b.mtl", "two")]));
  expect(text(await kept.read("a.mtl"))).toBe("one");
  expect(text(await kept.read("b.mtl"))).toBe("two");
  expect(kept.count).toBe(2);
});

test("counts folders as well when it looks through what was dropped", async () => {
  let opened = 0;
  class FileEntry {}
  /** Every folder has 100 folders in it. It would end only after more than are looked at. */
  class FolderEntry {
    fullPath = "/a";
    createReader() {
      opened += 1;
      let left = opened < 300;
      return {
        readEntries: (done: (all: FolderEntry[]) => void) => {
          const all = left ? Array.from({ length: 100 }, () => new FolderEntry()) : [];
          left = false;
          done(all);
        },
      };
    }
  }
  Object.assign(globalThis, {
    FileSystemFileEntry: FileEntry,
    FileSystemDirectoryEntry: FolderEntry,
  });
  const items = [{ webkitGetAsEntry: () => new FolderEntry() }];
  const data = { items, files: [] } as unknown as DataTransfer;
  expect(await filesFromDrop(data)).toEqual([]);
  expect(opened).toBeLessThanOrEqual(20_000);
});

test("prefers the file in the folder that the model names", async () => {
  const items = [item("a/skin.png"), item("a/two/skin.png"), item("a/one/x.gltf")];
  const source = modelFiles(items);
  expect(text(await source.read("../two/skin.png"))).toBe("a/two/skin.png");
  expect(text(await source.read("../skin.png"))).toBe("a/skin.png");
});

test("opens the first model of the topmost folder", () => {
  const items = [item("a/deep/1.glb"), item("a/readme.txt"), item("a/2.vrm"), item("a/3.glb")];
  expect(findModel(items)?.path).toBe("a/2.vrm");
  // A file that cannot be opened is chosen only when there is no other, to say why.
  expect(findModel([item("a.blend"), item("b/c.glb")])?.path).toBe("b/c.glb");
  expect(findModel([item("t.png"), item("a.blend")])?.path).toBe("a.blend");
  // Points and caches belong to another model, if there is one.
  expect(findModel([item("a.abc"), item("b/c.usda")])?.path).toBe("b/c.usda");
  expect(findModel([item("a.png"), item("b.xyz")])?.path).toBe("b.xyz");
  expect(findModel([item("a.png")])).toBeUndefined();
});

test("opens the model that is asked for, by its path or its name", async () => {
  const items = [item("a/1.glb"), item("a/deep/2.glb"), item("a/deep/2.png")];
  expect(text(await modelFiles(items, { main: "a/deep/2.glb" }).read())).toBe("a/deep/2.glb");
  const second = modelFiles(items, { main: "2.GLB" });
  expect(second.name).toBe("2.glb");
  expect(text(await second.read("2.png"))).toBe("a/deep/2.png");
  expect(await modelFiles(items, { main: "b/2.glb" }).read()).toBeUndefined();
  const none = modelFiles(items, { main: "none.glb" });
  expect([none.name, await none.read(), await none.read("2.png")]).toEqual([
    "none.glb",
    undefined,
    undefined,
  ]);
});

test("looks for added files from where the model is", async () => {
  const source = modelFiles([item("a/one/x.gltf")]);
  const more = withFiles(withFiles(source, [item("a/two/skin.png")]), [item("a/three/skin.png")]);
  expect(text(await more.read("../two/skin.png"))).toBe("a/two/skin.png");
  expect(text(await more.read("../three/skin.png"))).toBe("a/three/skin.png");
});

test("adds files to a model that is not a plain object", async () => {
  class Own {
    get name() {
      return "own.gltf";
    }
    async read() {
      return undefined;
    }
  }
  const more = withFiles(new Own(), [item("a.png")]);
  expect(more.name).toBe("own.gltf");
  expect(text(await more.read("a.png"))).toBe("a.png");
});

test("takes files without paths", async () => {
  const source = modelFiles([new File(["png"], "wood.png"), new File(["obj"], "box.obj")]);
  expect(source.name).toBe("box.obj");
  expect(text(await source.read("tex/wood.png"))).toBe("png");
});

test("looks in the files that were added later", async () => {
  const source = modelFiles([item("a.gltf")]);
  const more = withFiles(withFiles(source, [item("one.png")]), [
    item("a.gltf", "new"),
    new File(["2.png"], "2.png"),
  ]);
  expect(more.name).toBe("a.gltf");
  expect(text(await more.read())).toBe("a.gltf");
  expect(text(await more.read("images/one.png"))).toBe("one.png");
  expect(text(await more.read("images/2.png"))).toBe("2.png");
});

test("has nothing to read without files", async () => {
  const none = modelFiles([]);
  expect(none.name).toBe("");
  expect(await none.read()).toBeUndefined();
});

test("every kind of source becomes files", async () => {
  const file = new File(["obj"], "box.obj");
  expect(toFiles(file).name).toBe("box.obj");
  expect(text(await toFiles(file).read())).toBe("obj");
  const list = toFiles([new File(["png"], "wood.png"), file]);
  expect(list.name).toBe("box.obj");
  expect(text(await list.read("wood.png"))).toBe("png");
  const blob = toFiles(new Blob(["xyz"]));
  expect(blob.name).toBe("");
  expect(text(await blob.read())).toBe("xyz");
  expect(await blob.read("other")).toBeUndefined();
  const named = toFiles(new TextEncoder().encode("0 0 0"), "scan.xyz");
  expect(named.name).toBe("scan.xyz");
  expect(text(await named.read())).toBe("0 0 0");
  expect(toFiles(new Blob(["xyz"]), "scan.xyz").name).toBe("scan.xyz");
});
