import { expect, test } from "@playwright/test";

const [RED, GREEN, BLUE, WHITE] = ["255,0,0", "0,255,0", "0,0,255", "255,255,255"];

test.beforeEach(async ({ page }) => {
  page.on("pageerror", (e) => {
    throw e;
  });
  await page.goto("/");
  await page.waitForFunction(() => window.viewer);
});

for (const name of ["model.glb", "draco.glb", "ktx2.glb"]) {
  test(`shows ${name}`, async ({ page }) => {
    const { triangles, colors } = await page.evaluate(async (name) => {
      const viewer = window.viewer;
      if (!viewer) throw new Error("no viewer");
      const { triangles } = await viewer.load(name);
      viewer.setCamera({ eye: [0, 0, 4], target: [0, 0, 0], fov: 45, near: 0.1, far: 100 });
      viewer.render();
      const { width, height } = viewer.canvas;
      const context = new OffscreenCanvas(width, height).getContext("2d");
      context?.drawImage(viewer.canvas, 0, 0);
      const at = (x: number, y: number) =>
        [...(context?.getImageData(x * width, y * height, 1, 1).data ?? [])].slice(0, 3).join();
      const colors = [at(0.35, 0.35), at(0.65, 0.35), at(0.35, 0.65), at(0.65, 0.65)];
      return { triangles, colors };
    }, name);
    expect(triangles).toBe(2);
    expect(colors).toEqual([RED, GREEN, BLUE, WHITE]);
  });
}

test("lens3/glb shows a GLB, and says which part it does not have", async ({ page }) => {
  await page.goto("/glb/");
  await page.waitForFunction(() => window.viewer);
  const opened = await page.evaluate(async () => {
    const out: string[] = [];
    for (const name of ["model.glb", "draco.glb", "ktx2.glb", "splats.glb"]) {
      const load = window.viewer?.load(`/${name}`) ?? Promise.reject();
      out.push(
        await load.then(
          ({ triangles, images }) => `${triangles} ${images[0]?.state}`,
          (e) => `${e.name} ${e.code} ${e.message.split(":")[0]}`,
        ),
      );
    }
    return out;
  });
  expect(opened).toEqual([
    "2 shown",
    "ViewerError part Draco",
    "ViewerError part KTX2",
    "ViewerError part Gaussian splats",
  ]);
});

for (const path of ["/", "/glb/"]) {
  test(`has the same options at ${path}`, async ({ page }) => {
    await page.goto(path);
    await page.waitForFunction(() => window.viewer);
    const colors = await page.evaluate(async () => {
      const viewer = window.viewer;
      if (!viewer) throw new Error("no viewer");
      viewer.setToneMapping({ type: "linear", exposure: 0.5 });
      const camera = { eye: [0, 0, 4], target: [0, 0, 0], fov: 45, near: 0.1, far: 100 };
      const seen = new Set<string>();
      // Its size on the page, which it would only have a little later on its own.
      const [width, height] = [200, 200];
      viewer.resize(width, height);
      const context = new OffscreenCanvas(width, height).getContext("2d");
      viewer.addEventListener("render", () => {
        if (viewer.info === before) return;
        context?.clearRect(0, 0, width, height);
        context?.drawImage(viewer.canvas, 0, 0);
        const at = context?.getImageData(0.35 * width, 0.35 * height, 1, 1).data ?? [];
        seen.add([...at].slice(0, 3).join());
      });
      const before = viewer.info;
      await viewer.load("/model.glb", { camera, waitForImages: true, time: 0 });
      viewer.render();
      return [...seen];
    });
    expect(colors).toEqual(["188,0,0"]);
  });

  test(`puts a room around the model at ${path}`, async ({ page }) => {
    await page.goto(path);
    await page.waitForFunction(() => window.viewer);
    const same = await page.evaluate(async () => {
      const viewer = window.viewer;
      if (!viewer) throw new Error("no viewer");
      await viewer.load("/balls.glb");
      const shots = [undefined, {}, undefined].map((environment) => {
        viewer.setEnvironment(environment);
        return viewer.toDataURL({ width: 200, height: 200 });
      });
      return [shots[1] === shots[0], shots[2] === shots[0]];
    });
    expect(same).toEqual([false, true]);
  });
}

test("opens a file with every importer that the package has, and no CAD", async ({ page }) => {
  const names = [
    ...[
      "obj",
      "fbx",
      "usdz",
      "dae",
      "3mf",
      "bvh",
      "3ds",
      "pmx",
      "pcd",
      "off",
      "amf",
      "x3d",
      "abc",
    ].map((end) => `tube.${end}`),
    ...["house.vox", "splats.spz", "bracket.igs"],
  ];
  const opened = await page.evaluate(async (names) => {
    const out: Record<string, string> = {};
    for (const name of names) {
      out[name] = await (window.viewer?.load(name) ?? Promise.reject()).then(
        () => "opened",
        (e) => e.code ?? String(e),
      );
    }
    return out;
  }, names);
  const expected = names.map((name) => [name, name === "bracket.igs" ? "format" : "opened"]);
  expect(opened).toEqual(Object.fromEntries(expected));
});
