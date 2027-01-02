// packages/viewer on a page of its own, without packages/app.
import { expect, type Page, test } from "@playwright/test";
import type {
  CameraState,
  Controls,
  Environment,
  Lights,
  Shadows,
  ToneMapping,
  Viewer,
} from "miru3d";
import type { Editor } from "miru3d/edit";

const [RED, GREEN, BLUE, WHITE] = ["255,0,0", "0,255,0", "0,0,255", "255,255,255"];
const GREY = "128,128,128";

test.beforeEach(async ({ page }) => {
  page.on("pageerror", (e) => {
    throw e;
  });
  await page.goto("/");
  await page.waitForFunction(() => window.page);
});

/** Looks at the quad from the front, so that it fills the middle of the canvas. */
const quarters = (page: Page) =>
  page.evaluate(() => {
    const { viewer, colors } = window.page;
    viewer.setCamera({ eye: [0, 0, 4], target: [0, 0, 0], fov: 45, near: 0.1, far: 100 });
    return colors([
      [0.35, 0.35],
      [0.65, 0.35],
      [0.35, 0.65],
      [0.65, 0.65],
      [0.02, 0.02],
    ]);
  });

for (const name of [
  "quad.glb",
  "webp.glb",
  "ktx2.glb",
  "draco.glb",
  "meshopt.glb",
  "sparse.glb",
  "data.gltf",
  "outside/outside.gltf",
]) {
  test(`shows ${name}`, async ({ page }) => {
    const info = await page.evaluate((name) => window.page.viewer.load(name), name);
    expect(info).toMatchObject({ triangles: 2, missing: [], ignored: [] });
    expect(info?.images).toMatchObject([{ width: 64, height: 64, state: "shown" }]);
    expect(await quarters(page)).toEqual([RED, GREEN, BLUE, WHITE, GREY]);
  });
}

test("shows the older kind of material", async ({ page }) => {
  await page.evaluate(() => window.page.viewer.load("old-material.glb"));
  // It is lit, so only the strongest channel is known.
  const all = (await quarters(page)).slice(0, 3).map((c) => c.split(",").map(Number));
  expect(all.map((c) => c.indexOf(Math.max(...c)))).toEqual([0, 1, 2]);
  for (const c of all) expect(Math.max(...c) - Math.min(...c)).toBeGreaterThan(100);
});

test("shows bare metal in the light of a sky and a ground", async ({ page }) => {
  const balls = await page.evaluate(async () => {
    const { viewer, colors } = window.page;
    await viewer.load("balls.glb");
    viewer.setBackground(0xeceef0);
    viewer.setCamera({ eye: [0, 0, 20], target: [0, 0, 0], fov: 24, near: 0.1, far: 100 });
    // The canvas shows 8.5 m. Every ball is read from its top to its bottom, in seven columns.
    const at = (m: number) => 0.5 + m / (2 * 20 * Math.tan(Math.PI / 15));
    return [-2.5, 0, 2.5].map((center) => {
      const spots: [number, number][] = [];
      for (let y = -0.9; y < 0.95; y += 0.1)
        for (let x = -0.9; x < 0.95; x += 0.3)
          if (Math.hypot(x, y) < 0.95) spots.push([at(center + x), at(y)]);
      return colors(spots).map((c) => c.split(",").reduce((sum, v) => sum + Number(v) / 3, 0));
    });
  });
  const background = (0xec + 0xee + 0xf0) / 3;
  for (const ball of balls) {
    const mean = ball.reduce((sum, v) => sum + v, 0) / ball.length;
    expect(mean).toBeGreaterThan(background * 0.15);
    expect(mean).toBeLessThan(background);
  }
  // The rougher the metal, the softer the change from the sky to the ground.
  const [smooth = 0, half = 0, rough = 0] = balls.map((b) => Math.max(...b) - Math.min(...b));
  expect(smooth).toBeGreaterThan(half + 5);
  expect(half).toBeGreaterThan(rough + 5);
});

test("the reflections change nothing but metal", async ({ page }) => {
  const plain = ["tube.glb", "bracket.glb", "quad.glb", "old-material.glb", "splats.glb"];
  const shots = () =>
    page.evaluate(
      async (names) => {
        const { viewer } = window.page;
        const all: string[] = [];
        for (const name of names) {
          await viewer.load(name, { autoplay: false });
          all.push(viewer.toDataURL({ width: 400, height: 400 }));
        }
        return all;
      },
      [...plain, "balls.glb"],
    );
  const now = await shots();
  // The same page, with the reflections taken out of the shaders
  await page.addInitScript(() => {
    const { shaderSource } = WebGL2RenderingContext.prototype;
    WebGL2RenderingContext.prototype.shaderSource = function (shader, source) {
      shaderSource.call(this, shader, source.replace(/outLight \+= around[^;]*;/, ""));
    };
  });
  await page.goto("/");
  await page.waitForFunction(() => window.page);
  const without = await shots();
  plain.forEach((name, i) => {
    expect(now[i] === without[i], name).toBe(true);
  });
  expect(now.at(-1) === without.at(-1), "balls.glb").toBe(false);
});

test("decodes many Draco shapes, and goes on after one that is broken", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const { viewer, changed, code } = window.page;
    const many = (broken?: number) =>
      changed("draco.glb", (json) => {
        const [part] = json.meshes[0].primitives;
        for (let i = 0; i < 20; i++) {
          // In place of the shape, the broken one has the image.
          json.bufferViews.push(json.bufferViews[i === broken ? 1 : 0]);
          const copy = structuredClone(part);
          copy.extensions.KHR_draco_mesh_compression.bufferView = 2 + i;
          json.meshes[0].primitives.push(copy);
        }
      });
    const broken = await code(viewer.load(await many(3)));
    return { broken, triangles: (await viewer.load(await many())).triangles };
  });
  expect(found).toEqual({ broken: "broken", triangles: 42 });
});

test("lets the GPU build all shaders at once, and tells it nothing twice", async ({ page }) => {
  const calls = await page.evaluate(async () => {
    const { viewer } = window.page;
    const calls: string[] = [];
    const gl = WebGL2RenderingContext.prototype;
    const { linkProgram, getProgramParameter, uniform4fv } = gl;
    gl.linkProgram = function (program) {
      calls.push("link");
      linkProgram.call(this, program);
    };
    gl.getProgramParameter = function (program, name) {
      calls.push("wait");
      return getProgramParameter.call(this, program, name);
    };
    await viewer.load("glass.glb");
    viewer.render();
    const built = calls.splice(0).join(" ");
    gl.uniform4fv = function (...args: Parameters<typeof uniform4fv>) {
      calls.push("tell");
      uniform4fv.apply(this, args);
    };
    await viewer.load("quad.glb");
    viewer.render();
    calls.length = 0;
    viewer.render();
    return { built, told: calls.length };
  });
  // The last one turns what is behind the glass into light.
  expect(calls.built).toMatch(/^link( link)+( wait)+( link wait)?$/);
  expect(calls.told).toBe(0);
});

test("draws many parts in few calls, and of two in the same place the later one", async ({
  page,
}) => {
  const seen = await page.evaluate(async () => {
    const { viewer, changed, colors, startEditor } = window.page;
    let draws = 0;
    const gl = WebGL2RenderingContext.prototype;
    const { drawElements, drawElementsInstanced } = gl;
    gl.drawElements = function (...args: Parameters<typeof drawElements>) {
      draws++;
      drawElements.apply(this, args);
    };
    gl.drawElementsInstanced = function (...args: Parameters<typeof drawElementsInstanced>) {
      draws++;
      drawElementsInstanced.apply(this, args);
    };
    /** Red and blue squares, each at its place, which share their shapes or have one each */
    const open = async (squares: string, place: (i: number) => number[], shared: boolean) => {
      const file = await changed("quad.glb", (json) => {
        json.materials = [
          [1, 0, 0, 1],
          [0, 0, 1, 1],
        ].map((baseColorFactor) => ({
          pbrMetallicRoughness: { baseColorFactor },
          extensions: { KHR_materials_unlit: {} },
        }));
        const [primitive] = json.meshes[0].primitives;
        const mesh = (material: number) => ({ primitives: [{ ...primitive, material }] });
        const kinds = [...squares].map((c) => "rb".indexOf(c));
        json.meshes = shared ? [mesh(0), mesh(1)] : kinds.map(mesh);
        json.nodes = kinds.map((kind, i) => ({
          mesh: shared ? kind : i,
          translation: place(i),
        }));
        json.scenes = [{ nodes: kinds.map((_, i) => i) }];
      });
      await viewer.load(file);
      viewer.setCamera({ eye: [0, 0, 4], target: [0, 0, 0], fov: 45, near: 0.1, far: 100 });
      draws = 0;
      return colors([[0.5, 0.5]])[0];
    };
    const out = [];
    for (const shared of [true, false]) {
      await open("rb".repeat(100), (i) => [3 * (i % 20), 3 * Math.floor(i / 20), 0], shared);
      const calls = draws;
      const same = [];
      for (const squares of ["rbr", "rb", "rrbbrrb", "brbbr"])
        same.push(await open(squares, () => [0, 0, 0], shared));
      // Without the last one, the one before it is seen.
      const editor = await startEditor(viewer);
      editor.select(4);
      editor.remove();
      same.push(colors([[0.5, 0.5]])[0]);
      editor.undo();
      same.push(colors([[0.5, 0.5]])[0]);
      editor.dispose();
      out.push({ calls, same });
    }
    return out;
  });
  for (const { calls, same } of seen) {
    expect(calls).toBe(2);
    expect(same).toEqual([RED, BLUE, BLUE, RED, BLUE, RED]);
  }
});

test("loads the decoders only for the models that need them", async ({ page }) => {
  const asked: string[] = [];
  page.context().on("request", (r) => asked.push(r.url()));
  const parts = () => asked.filter((u) => /decoder|draco_bg|basis/.test(u)).length;
  await page.evaluate(() => window.page.viewer.load("meshopt.glb"));
  expect(parts()).toBe(0);
  await page.evaluate(() => window.page.viewer.load("draco.glb"));
  expect(parts()).toBeGreaterThan(0);
});

for (const [name, importer, format] of [
  ["tube.fbx", "fbx", "FBX 7.4"],
  ["tube-packed.fbx", "fbx", "FBX 7.4"],
  ["tube.obj", "mesh", "OBJ"],
  ["tube.stl", "mesh", "STL"],
  ["tube.ply", "mesh", "PLY"],
  ["tube.usda", "usd", "USDA"],
  ["tube.usdc", "usd", "USDC"],
  ["tube.usdz", "usd", "USDZ"],
  ["tube.dae", "dae", "COLLADA 1.4"],
  ["tube.3mf", "3mf", "3MF"],
] as const) {
  test(`shows ${name} like its GLB, and loads the importer once`, async ({ page }) => {
    const asked: string[] = [];
    page.context().on("request", (r) => asked.push(r.url()));
    const load = (name: string) =>
      page.evaluate(async (name) => {
        const { viewer, colors } = window.page;
        const info = await viewer.load(name, { autoplay: false });
        viewer.setCamera({ eye: [0, 1, 6], target: [0, 1, 0], fov: 30, near: 0.1, far: 100 });
        const spots: [number, number][] = [];
        for (let y = 0.25; y < 0.8; y += 0.1) spots.push([0.46, y], [0.54, y]);
        return { info, colors: colors([[0.02, 0.5], ...spots]), animations: viewer.animations };
      }, name);
    const glb = await load("tube.glb");
    expect(asked.filter((u) => u.includes("miru3d_import"))).toEqual([]);
    expect(asked.filter((u) => u.includes(".worker"))).toEqual([]);

    const own = await load(name);
    const wasm = asked.filter((u) => u.includes("miru3d_import"));
    expect(wasm).toHaveLength(1);
    expect(wasm[0]).toContain(`miru3d_import_${importer}_bg`);
    expect(asked.filter((u) => u.includes(`${importer}.worker`))).toHaveLength(1);

    const bones = ["fbx", "usd", "dae"].includes(importer);
    expect(own.info).toMatchObject({
      ...{
        format,
        unit: importer !== "mesh",
        triangles: glb.info?.triangles,
        bones: bones ? 2 : 0,
      },
      ...{ missing: [], ignored: [] },
    });
    for (const side of ["min", "max"] as const) {
      own.info?.[side].forEach((v, i) => {
        expect(v).toBeCloseTo(glb.info?.[side][i] ?? 99, 3);
      });
    }
    expect(own.animations.map((a) => a.duration.toFixed(2))).toEqual(bones ? ["1.00"] : []);
    // The STL and the PLY have no image, so it is enough that they are there.
    if (name === "tube.stl" || name === "tube.ply") {
      expect(own.colors.slice(1)).not.toContain(own.colors[0]);
      return;
    }
    // A 3MF has no normals, so its flat faces are shaded a little differently.
    const near = importer === "3mf" ? 24 : 12;
    own.colors.forEach((c, i) => {
      const other = glb.colors[i]?.split(",").map(Number) ?? [];
      c.split(",").forEach((v, k) => {
        expect(Math.abs(Number(v) - (other[k] ?? 999)), `${i}: ${c}`).toBeLessThan(near);
      });
    });
  });
}

test("shows the bones of a BVH as lines, and loads the importer once", async ({ page }) => {
  const asked: string[] = [];
  page.context().on("request", (r) => asked.push(r.url()));
  await page.evaluate(() => window.page.viewer.load("tube.glb"));
  expect(asked.filter((u) => /miru3d_import|\.worker/.test(u))).toEqual([]);
  const { info, changed } = await page.evaluate(async () => {
    const { viewer } = window.page;
    const info = await viewer.load("tube.bvh", { autoplay: false });
    const first = viewer.toDataURL();
    viewer.seek(0.5);
    return { info, changed: viewer.toDataURL() !== first };
  });
  expect(info).toMatchObject({ format: "BVH", unit: false, bones: 2, lines: 2, triangles: 0 });
  expect(changed).toBe(true);
  const wasm = asked.filter((u) => u.includes("miru3d_import"));
  expect(wasm).toHaveLength(1);
  expect(wasm[0]).toContain("miru3d_import_bvh_bg");
});

for (const [name, importer, expected] of [
  ["house.vox", "vox", { format: "VOX 200", unit: false, bones: 0, ignored: ["hidden"] }],
  ["tube.3ds", "3ds", { format: "3DS", unit: false, bones: 0, ignored: [] }],
  ["tube.pmx", "mmd", { format: "PMX 2.0", unit: false, bones: 2, ignored: [] }],
  ["tube.pmd", "mmd", { format: "PMD", unit: false, bones: 2, ignored: [] }],
  ["tube.pcd", "points", { format: "PCD", unit: false, triangles: 0, ignored: [] }],
  ["tube.xyz", "points", { format: "XYZ", unit: false, triangles: 0, ignored: [] }],
  ["tube.off", "off", { format: "OFF", unit: false, bones: 0, ignored: [] }],
  ["tube.amf", "amf", { format: "AMF", unit: true, bones: 0, ignored: [] }],
  ["tube.wrl", "x3d", { format: "VRML 2.0", unit: true, bones: 0, ignored: [] }],
  ["tube.x3d", "x3d", { format: "X3D 3.3", unit: true, bones: 2, ignored: [] }],
] as const) {
  test(`shows ${name} in its colors, and loads the importer once`, async ({ page }) => {
    const asked: string[] = [];
    page.context().on("request", (r) => asked.push(r.url()));
    await page.evaluate(() => window.page.viewer.load("tube.glb"));
    expect(asked.filter((u) => /miru3d_import|\.worker/.test(u))).toEqual([]);
    const { info, seen } = await page.evaluate(async (name) => {
      const { viewer, colors } = window.page;
      const info = await viewer.load(name);
      const spots: [number, number][] = [];
      for (let x = 0.05; x < 1; x += 0.05) for (let y = 0.05; y < 1; y += 0.05) spots.push([x, y]);
      return { info, seen: colors(spots) };
    }, name);
    expect(info).toMatchObject({ missing: [], ...expected });
    expect(new Set(seen).size).toBeGreaterThan(4);
    const wasm = asked.filter((u) => u.includes("miru3d_import"));
    expect(wasm).toHaveLength(1);
    expect(wasm[0]).toContain(`miru3d_import_${importer}_bg`);
    expect(asked.filter((u) => u.includes(`${importer}.worker`))).toHaveLength(1);
  });
}

test("shows an Alembic as it starts, and loads the importer once", async ({ page }) => {
  const asked: string[] = [];
  page.context().on("request", (r) => asked.push(r.url()));
  const info = await page.evaluate(() => window.page.viewer.load("tube.abc"));
  expect(info).toMatchObject({ format: "Alembic", unit: false, triangles: 116, bones: 0 });
  expect(info).toMatchObject({ ignored: ["animations"], missing: [] });
  expect(asked.filter((u) => u.includes("miru3d_import"))).toHaveLength(1);
  expect(asked.filter((u) => u.includes("abc.worker"))).toHaveLength(1);
});

/** What of fixtures/splats.* is seen from the front or, with -1, from the back. x and y in meters */
const splatColors = (page: Page, side: 1 | -1, spots: [number, number][]) =>
  page.evaluate(
    async ([side, spots]) => {
      const { viewer } = window.page;
      viewer.setCamera({ eye: [0, 0, side * 8], target: [0, 0, 0], fov: 45, near: 0.1, far: 100 });
      // In order at once, also when the camera was somewhere else a moment ago
      const image = new Image();
      image.src = viewer.toDataURL();
      await image.decode();
      const { width, height } = image;
      const copy = new OffscreenCanvas(width, height).getContext("2d");
      copy?.drawImage(image, 0, 0);
      const meter = height / (2 * 8 * Math.tan(Math.PI / 8));
      return spots.map(([x, y]) => {
        const at = [width / 2 + x * side * meter, height / 2 - y * meter] as const;
        return [...(copy?.getImageData(...at, 1, 1).data.slice(0, 3) ?? [])];
      });
    },
    [side, spots] as const,
  );
const near = (a: number[] | undefined, b: readonly number[] | undefined, most: number) =>
  a?.length === 3 && a.every((v, i) => Math.abs(v - (b?.[i] ?? 999)) <= most);

for (const [name, format, importer, most] of [
  ["splats.glb", "GLB", false, 0],
  ["splats.ply", "PLY", true, 2],
  ["splats-packed.ply", "PLY", true, 12],
  ["splats.splat", "SPLAT", true, undefined],
  ["splats.spz", "SPZ 3", true, 4],
  ["splats-2.spz", "SPZ 2", true, 4],
  ["splats-4.spz", "SPZ 4", true, 4],
] as const) {
  test(`shows ${name} from both sides, and loads its parts once`, async ({ page }) => {
    const asked: string[] = [];
    page.context().on("request", (r) => asked.push(r.url()));
    const load = (name: string) => page.evaluate((n) => window.page.viewer.load(n), name);
    await load("quad.glb");
    expect(asked.filter((u) => /splat|\.worker/.test(u))).toEqual([]);
    const loadAndHearOfWorker = () =>
      Promise.all([
        load(name),
        page.context().waitForEvent("request", (r) => /splats\.worker/.test(r.url())),
      ]);
    const [info] = await loadAndHearOfWorker();
    const count = (what: RegExp) => asked.filter((u) => what.test(u)).length;
    const once = () => {
      expect(count(/miru3d_import_splat_bg/)).toBe(importer ? 1 : 0);
      expect(count(/miru3d_import/)).toBe(importer ? 1 : 0);
      expect(count(/splats\.worker/)).toBe(1);
    };
    once();
    expect(info).toMatchObject({
      ...{ format, unit: !importer, splats: 7 },
      ...{ points: 0, triangles: 0, ignored: [], missing: [] },
    });
    for (const [side, want] of [
      ["min", [-1, -1, -0.5]],
      ["max", [1, 2, 0.5]],
    ] as const)
      for (const [i, v] of want.entries()) expect(info?.[side][i]).toBeCloseTo(v, 2);

    // The four corners, the middle, and on both sides of the long one
    const along = [0.35 * Math.cos(Math.PI / 6), 0.35 * Math.sin(Math.PI / 6)] as const;
    const spots: [number, number][] = [
      ...([
        [-1, 1],
        [1, 1],
        [-1, -1],
        [1, -1],
        [0, 0],
        [0, 2],
      ] as [number, number][]),
      ...([
        [along[0], 2 + along[1]],
        [along[0], 2 - along[1]],
      ] as [number, number][]),
    ];
    const seen = {
      front: await splatColors(page, 1, spots),
      back: await splatColors(page, -1, spots),
    };
    once();
    const grey = [128, 128, 128];
    const corners = [
      [255, 0, 0],
      [0, 255, 0],
      [0, 0, 255],
      [255, 255, 255],
    ];
    for (const [side, middle] of [
      ["front", [255, 255, 0]],
      ["back", [128, 0, 255]],
    ] as const) {
      for (const [i, color] of [...corners, middle].entries())
        expect(
          near(seen[side][i], color, Math.max(4, most ?? 0)),
          `${side} ${i} ${seen[side][i]}`,
        ).toBe(true);
      expect(near(seen[side][6], grey, 10), `along, ${side}`).toBe(false);
      expect(near(seen[side][7], grey, 3), `across, ${side} ${seen[side][7]}`).toBe(true);
    }
    // Its color changes with the direction in the same way in every format that can say so.
    expect(near(seen.front[5], seen.back[5], 20)).toBe(most === undefined);
    if (most === undefined) return;
    await load("splats.glb");
    for (const side of [1, -1] as const) {
      const [want] = await splatColors(page, side, [[0, 2]]);
      const own = seen[side === 1 ? "front" : "back"][5];
      expect(near(own, want, most), `${own} and ${want}`).toBe(true);
    }
  });
}

test("brings splats into order again while the camera moves", async ({ page }) => {
  await page.evaluate(() => window.page.viewer.load("splats.spz"));
  const middle = (z: number) =>
    page.evaluate((z) => {
      const { viewer, colors } = window.page;
      viewer.setCamera({ eye: [0, 0, z], target: [0, 0, 0], fov: 45, near: 0.1, far: 100 });
      return colors([[0.5, 0.5]])[0];
    }, z);
  await expect.poll(() => middle(8)).toMatch(/^25\d,25\d,\d$/);
  await expect.poll(() => middle(-8)).toMatch(/^12\d,\d,25\d$/);
});

test("has a reason for splats that it cannot show, and keeps the model", async ({ page }) => {
  await page.evaluate(() => window.page.viewer.load("quad.glb"));
  const reasons = await page.evaluate(async () => {
    const { viewer, folder, code } = window.page;
    const out: string[] = [];
    for (const name of [
      "splats.ply",
      "splats-packed.ply",
      "splats.splat",
      "splats.spz",
      "splats-4.spz",
    ]) {
      const bytes = await folder(name).read();
      const half = bytes?.slice(0, bytes.length - 60);
      out.push(await code(viewer.load({ name, read: async () => half })));
    }
    return out;
  });
  expect(reasons).toEqual(["truncated", "truncated", "truncated", "truncated", "truncated"]);
  expect(await quarters(page)).toEqual([RED, GREEN, BLUE, WHITE, GREY]);
});

test("puts a 3MF together with its colors", async ({ page }) => {
  const info = await page.evaluate(() => window.page.viewer.load("tube-colors.3mf"));
  expect(info).toMatchObject({ format: "3MF", unit: true, triangles: 36, ignored: [] });
});

test("stops an importer, and the later model wins", async ({ page }) => {
  await page.context().route(/miru3d_import_fbx/, () => {});
  const results = await page.evaluate(async () => {
    const { viewer, code } = window.page;
    const stop = new AbortController();
    const stopped = code(viewer.load("tube.fbx", { signal: stop.signal }));
    setTimeout(() => stop.abort(), 100);
    const first = await stopped;
    const earlier = viewer.load("tube.fbx");
    await new Promise((done) => setTimeout(done, 100));
    const overtaken = code(earlier);
    const later = await viewer.load("quad.glb");
    return [first, await overtaken, later.triangles];
  });
  const stopped = expect.stringContaining("AbortError");
  expect(results).toEqual([stopped, stopped, 2]);
});

test("opens files that a user chose, and bytes that are given a name", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const { viewer, code } = window.page;
    const file = async (name: string) => new File([await (await fetch(name)).blob()], name);
    const [obj, mtl, png] = [
      await file("tube.obj"),
      await file("tube.mtl"),
      await file("tube.png"),
    ];
    const alone = await viewer.load(obj);
    const list = new DataTransfer();
    for (const f of [png, mtl, obj]) list.items.add(f);
    const all = await viewer.load(list.files);
    const points = new Uint8Array(await (await file("tube.xyz")).arrayBuffer());
    const named = await viewer.load(points, { name: "scan.xyz" });
    return {
      alone: [alone.format, alone.missing.length > 0, alone.images.length],
      all: [all.format, all.missing, all.images.map((i) => i.state)],
      nameless: await code(viewer.load(new Blob([points]))),
      named: [named.format, named.points > 0],
    };
  });
  expect(found).toEqual({
    alone: ["OBJ", true, 0],
    all: ["OBJ", [], ["shown"]],
    nameless: "format",
    named: ["XYZ", true],
  });
});

test("does nothing after it was disposed, and says so when asked to load", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const { Viewer, code } = window.page;
    const viewer = new Viewer(document.createElement("canvas"));
    await viewer.load("quad.glb");
    const loading = code(viewer.load("tube.glb"));
    viewer.dispose();
    viewer.dispose();
    viewer.fit();
    viewer.resize(10, 10);
    viewer.render();
    const image = await viewer.toBlob().catch((e: unknown) => String(e));
    return [viewer.disposed, await loading, await code(viewer.load("quad.glb")), image];
  });
  const gone = expect.stringContaining("InvalidStateError");
  expect(found).toEqual([true, gone, gone, gone]);
});

test("a load that waits for the GPU ends when the viewer is disposed or told to stop", async ({
  page,
}) => {
  const found = await page.evaluate(async () => {
    const { Viewer, code } = window.page;
    const wait = (time: number) => new Promise((done) => setTimeout(done, time));
    const lost = async () => {
      const viewer = new Viewer(document.createElement("canvas"));
      await viewer.load("quad.glb");
      const gone = new Promise((done) => viewer.addEventListener("lost", done, { once: true }));
      viewer.canvas.getContext("webgl2")?.getExtension("WEBGL_lose_context")?.loseContext();
      await gone;
      return viewer;
    };
    const one = await lost();
    const disposed = code(one.load("tube.glb"));
    await wait(300);
    one.dispose();

    const two = await lost();
    const stop = new AbortController();
    const stopped = code(two.load("tube.glb", { signal: stop.signal }));
    await wait(300);
    stop.abort();
    const out = [await disposed, await stopped];
    two.dispose();
    return out;
  });
  expect(found).toEqual([
    expect.stringContaining("InvalidStateError"),
    expect.stringContaining("AbortError"),
  ]);
});

test("a signal that has stopped already does not end the load that is running", async ({
  page,
}) => {
  const found = await page.evaluate(async () => {
    const { viewer, code } = window.page;
    const running = viewer.load("tube.fbx");
    const stopped = await code(viewer.load("quad.glb", { signal: AbortSignal.abort() }));
    return [stopped, (await running).format];
  });
  expect(found).toEqual([expect.stringContaining("AbortError"), "FBX 7.4"]);
});

test("a file that never comes does not keep a load from ending", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const { viewer, code } = window.page;
    const never = { name: "a.glb", read: () => new Promise<undefined>(() => {}) };
    const stop = new AbortController();
    const stopped = code(viewer.load(never, { signal: stop.signal }));
    stop.abort();
    const overtaken = code(viewer.load(never));
    const crash = new AbortController();
    const crashed = code(viewer.load(never, { signal: crash.signal }));
    crash.abort(new WebAssembly.RuntimeError("not a crash"));
    await crashed;
    const info = await viewer.load("quad.glb");
    return [await stopped, await overtaken, info.triangles];
  });
  const aborted = expect.stringContaining("AbortError");
  expect(found).toEqual([aborted, aborted, 2]);
});

test("an image that never comes does not keep a load from ending", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const { viewer, folder, code } = window.page;
    const from = folder("outside/outside.gltf");
    let asked = Promise.withResolvers<void>();
    const read = (name?: string) => {
      if (!name?.endsWith(".png")) return from.read(name);
      asked.resolve();
      return new Promise<undefined>(() => {});
    };
    const stop = new AbortController();
    const stopped = viewer.load({ name: "outside.gltf", read }, { signal: stop.signal });
    await asked.promise;
    stop.abort();
    const first = (await stopped).images.map((i) => i.state);
    asked = Promise.withResolvers<void>();
    const overtaken = code(viewer.load({ name: "outside.gltf", read }));
    await asked.promise;
    await viewer.load("quad.glb");
    return [first, await overtaken];
  });
  expect(found).toEqual([["missing"], expect.stringContaining("AbortError")]);
});

test("the importers can come when the first model needs one", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const { Viewer, code } = window.page;
    let asked = 0;
    const importers = () => {
      asked += 1;
      throw new Error("offline");
    };
    const viewer = new Viewer(document.createElement("canvas"), { importers });
    const glb = await code(viewer.load("quad.glb"));
    const obj = [await code(viewer.load("tube.obj")), await code(viewer.load("tube.obj"))];
    viewer.dispose();
    let given = 0;
    const none = new Viewer(document.createElement("canvas"), {
      importers: async () => {
        given += 1;
        return [];
      },
    });
    const twice = [await code(none.load("tube.obj")), await code(none.load("tube.obj"))];
    none.dispose();
    return [glb, obj, asked, twice, given];
  });
  expect(found).toEqual(["opened", ["part", "part"], 2, ["format", "format"], 1]);
});

test("the later importer of a format is used, and one that cannot start is a missing part", async ({
  page,
}) => {
  const found = await page.evaluate(async () => {
    const { Viewer, code } = window.page;
    const asked: string[] = [];
    const importer = (name: string) => ({
      formats: ["obj" as const],
      start(): Worker {
        asked.push(name);
        throw new Error("workers are not allowed here");
      },
    });
    const canvas = document.createElement("canvas");
    const viewer = new Viewer(canvas, { importers: [importer("first"), importer("second")] });
    const failed = await code(viewer.load("tube.obj"));
    viewer.dispose();
    return [failed, asked];
  });
  expect(found).toEqual(["part", ["second"]]);
});

test("names a format that has no importer", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const viewer = new window.page.Viewer(document.createElement("canvas"));
    const e = await viewer.load("tube.fbx").catch((e: unknown) => e);
    viewer.dispose();
    return e instanceof Error && "code" in e && "format" in e ? [e.code, e.format] : String(e);
  });
  expect(found).toEqual(["format", "fbx"]);
});

test("says when a decoder cannot be loaded, and works when it can", async ({ page }) => {
  const open = (name: string) =>
    page.evaluate((name) => window.page.code(window.page.viewer.load(name)), name);
  await open("quad.glb");
  await page.context().route(/draco_bg|basis_transcoder|import_fbx/, (r) => r.abort());
  expect(await open("draco.glb")).toBe("part");
  expect(await open("ktx2.glb")).toBe("part");
  expect(await open("tube.fbx")).toBe("part");
  // The model before it is still there.
  expect(await quarters(page)).toEqual([RED, GREEN, BLUE, WHITE, GREY]);
  await page.context().unroute(/draco_bg|basis_transcoder|import_fbx/);
  expect(await open("draco.glb")).toBe("opened");
});

test("shows the shape without its image, and names the file", async ({ page }) => {
  const image = "images/four colors.png";
  const load = (hidden: string[]) =>
    page.evaluate((hidden) => {
      const { viewer, folder } = window.page;
      return viewer.load(folder("outside/outside.gltf", hidden));
    }, hidden);
  expect(await load([image])).toMatchObject({ triangles: 2, missing: [image] });
  const [corner, , , , outside] = await quarters(page);
  expect(corner).not.toBe(GREY);
  expect(corner).not.toBe(RED);
  expect(outside).toBe(GREY);
  expect(await load([])).toMatchObject({ missing: [], files: 3 });
  expect(await quarters(page)).toEqual([RED, GREEN, BLUE, WHITE, GREY]);
});

/** The four colors as a TGA, in one of the ways that programs write it */
function tga(way: "plain" | "packed" | "palette"): number[] {
  const colors = [RED, GREEN, BLUE, WHITE].map((c) => c.split(",").map(Number).reverse());
  const size = 16;
  // A palette of 24 bits, or points of 32. Only the packed kind starts at the top.
  const kinds = { plain: [0, 2], packed: [0, 10], palette: [1, 1] };
  const [own, kind] = kinds[way] as [number, number];
  const head = [0, own, kind, 0, 0, own * 4, 0, own * 24, 0, 0, 0, 0, size, 0, size, 0];
  const out = [...head, own ? 8 : 32, way === "packed" ? 32 : 0, ...(own ? colors.flat() : [])];
  for (let y = 0; y < size; y++) {
    const lower = way === "packed" ? y >= size / 2 : y < size / 2;
    for (const i of lower ? [2, 3] : [0, 1]) {
      // The last number says how clear it is, but the head does not know of it.
      const point = [...(colors[i] ?? []), 0];
      if (way === "packed") out.push(128 + size / 2 - 1, ...point);
      else for (let x = 0; x < size / 2; x++) out.push(...(own ? [i] : point));
    }
  }
  return out;
}

for (const way of ["plain", "packed", "palette"] as const) {
  test(`shows a TGA image that is ${way}`, async ({ page }) => {
    const load = (bytes: number[]) =>
      page.evaluate(async (bytes) => {
        const { viewer, folder } = window.page;
        const from = folder("outside/outside.gltf");
        const text = new TextDecoder().decode(await from.read());
        const model = new TextEncoder().encode(text.replace(/"[^"]*\.png"/, '"a.tga"'));
        const read = async (name?: string) =>
          name === undefined ? model : name === "a.tga" ? new Uint8Array(bytes) : from.read(name);
        return viewer.load({ name: "a.gltf", read });
      }, bytes);
    const info = await load(tga(way));
    expect(info?.images).toMatchObject([{ type: "tga", state: "shown", width: 16, height: 16 }]);
    expect(await quarters(page)).toEqual([RED, GREEN, BLUE, WHITE, GREY]);
    expect((await load(tga(way).slice(0, 60)))?.images).toMatchObject([{ state: "broken" }]);
  });
}

test("has a reason for everything it cannot show", async ({ page }) => {
  const reasons = await page.evaluate(async () => {
    const { viewer, folder, code } = window.page;
    const glb = await folder("quad.glb").read();
    if (!glb) return [];
    return [
      await code(viewer.load(folder("outside/outside.gltf", ["outside.bin"]))),
      await code(viewer.load(glb.slice(0, 700))),
      await code(viewer.load(new TextEncoder().encode("solid thing"))),
      await code(viewer.load(new TextEncoder().encode('{"asset":{"version":"1.0"}}'))),
      await code(viewer.load(new TextEncoder().encode('{"asset":{"version":"2.0"}}'))),
      await code(viewer.load({ name: "gone.glb", read: async () => undefined })),
    ];
  });
  expect(reasons).toEqual([
    "missing outside.bin",
    "truncated",
    "format",
    "version",
    "empty",
    "read",
  ]);
});

test("refuses a small file that asks for all memory, and opens the next one", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const { viewer, folder, code } = window.page;
    // Accessors without data stand for zeros: these 400 bytes ask for 3.6 GB.
    const zeros = { componentType: 5126, count: 80_000_000, type: "VEC3" };
    const wide = { componentType: 5126, count: 60_000_000, type: "VEC4" };
    const attributes = { POSITION: 0, NORMAL: 0, COLOR_0: 1, JOINTS_0: 1, WEIGHTS_0: 1 };
    const file = {
      asset: { version: "2.0" },
      accessors: [zeros, wide],
      meshes: [{ primitives: [{ attributes }] }],
      nodes: [{ mesh: 0 }],
    };
    const reason = await code(viewer.load(new TextEncoder().encode(JSON.stringify(file))));
    const next = await viewer.load(folder("quad.glb"));
    return { reason, triangles: next?.triangles };
  });
  expect(found).toMatchObject({ reason: "too-large", triangles: 2 });
});

/** Counts the images that the browser decodes from now on. */
const countDecoded = (page: Page) =>
  page.evaluate(() => {
    const real = createImageBitmap;
    const counted = (...args: Parameters<typeof real>) => {
      window.decoded = (window.decoded ?? 0) + 1;
      return real(...args);
    };
    Object.assign(window, { createImageBitmap: counted });
  });

test("does not decode a small BMP that says it is huge", async ({ page }) => {
  await countDecoded(page);
  const found = await page.evaluate(async () => {
    const { viewer, folder } = window.page;
    // Packed, and it ends at once: 1078 bytes for what would be 3.6 GB
    const image = new Uint8Array(1080);
    const view = new DataView(image.buffer);
    image.set([0x42, 0x4d]);
    const side = 30_000;
    for (const [at, v] of [
      [2, 1080],
      [10, 1078],
      [14, 40],
      [18, side],
      [22, side],
      [26, 1 | (8 << 16)],
      [30, 1],
      [34, 2],
    ] as const)
      view.setUint32(at, v, true);
    image[1079] = 1;
    const { read } = folder("outside/outside.gltf");
    const info = await viewer.load({
      name: "outside.gltf",
      read: async (name) => (name?.endsWith(".png") ? image : read(name)),
    });
    return { images: info.images, decoded: window.decoded };
  });
  expect(found.images).toMatchObject([{ type: "bmp", state: "broken" }]);
  expect(found.decoded).toBeUndefined();
});

test("does not decode a small PNG that says it is huge", async ({ page }) => {
  await countDecoded(page);
  const found = await page.evaluate(async () => {
    const { viewer, folder } = window.page;
    const crc = (bytes: Uint8Array) => {
      let c = ~0;
      for (const b of bytes) {
        c ^= b;
        for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
      }
      return ~c >>> 0;
    };
    const chunk = (type: string, data: Uint8Array) => {
      const out = new Uint8Array(12 + data.length);
      const view = new DataView(out.buffer);
      view.setUint32(0, data.length);
      out.set(new TextEncoder().encode(type), 4);
      out.set(data, 8);
      view.setUint32(8 + data.length, crc(out.subarray(4, 8 + data.length)));
      return out;
    };
    const side = 24000;
    const head = new Uint8Array(13);
    new DataView(head.buffer).setUint32(0, side);
    new DataView(head.buffer).setUint32(4, side);
    head.set([1, 0, 0, 0, 0], 8);
    const rows = new Blob([new Uint8Array(side * (1 + side / 8))]);
    const packed = rows.stream().pipeThrough(new CompressionStream("deflate"));
    const data = new Uint8Array(await new Response(packed).arrayBuffer());
    const png = new Uint8Array(
      await new Blob([
        new Uint8Array([137, 80, 78, 71, 13, 10, 26, 10]),
        chunk("IHDR", head),
        chunk("IDAT", data),
        chunk("IEND", new Uint8Array()),
      ]).arrayBuffer(),
    );
    const from = folder("outside/outside.gltf");
    const read = async (name?: string) => (name?.endsWith(".png") ? png : from.read(name));
    const info = await viewer.load({ name: "a.gltf", read });
    return { images: info?.images, decoded: window.decoded, size: png.length };
  });
  expect(found.images).toMatchObject([{ type: "png", state: "broken" }]);
  expect(found.size).toBeLessThan(200_000);
  expect(found.decoded).toBeUndefined();
});

test("counts what a strip turns into before it takes the memory", async ({ page }) => {
  const reason = await page.evaluate(async () => {
    const { viewer, code } = window.page;
    const file = {
      asset: { version: "2.0" },
      accessors: [
        { componentType: 5126, count: 3, type: "VEC3" },
        { componentType: 5125, count: 90_000_000, type: "SCALAR" },
      ],
      meshes: [{ primitives: [{ attributes: { POSITION: 0 }, indices: 1, mode: 5 }] }],
      nodes: [{ mesh: 0 }],
    };
    return code(viewer.load(new TextEncoder().encode(JSON.stringify(file))));
  });
  expect(reason).toBe("too-large");
});

test("after the WASM has stopped, nothing calls it and every load says so", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const { viewer, folder, code } = window.page;
    await viewer.load(folder("moves.glb"));
    const model = new TextEncoder().encode(
      JSON.stringify({
        asset: { version: "2.0" },
        buffers: [{ uri: "a.bin", byteLength: 4 }],
        bufferViews: [{ buffer: 0, byteLength: 4 }],
      }),
    );
    const failing = (error: Error) => ({
      name: "a.gltf",
      read: async (name?: string) => {
        if (name) throw error;
        return model;
      },
    });
    const other = new window.page.Viewer(document.createElement("canvas"));
    await other.load("quad.glb");
    const told: unknown[] = [];
    other.addEventListener("error", (e) => told.push((e as CustomEvent).detail.code));
    const said = await code(viewer.load(failing(new Error("crashed: no"))));
    const still = (await viewer.load(folder("moves.glb")))?.triangles;
    const first = await code(viewer.load(failing(new WebAssembly.RuntimeError("unreachable"))));
    viewer.resize(300, 200);
    viewer.rotate(0.1, 0.1);
    viewer.fit();
    viewer.seek(0);
    viewer.setBackground(0xffffff);
    viewer.render();
    const again = await code(viewer.load(folder("quad.glb")));
    other.render();
    const others = [...told, await code(other.load("quad.glb"))];
    try {
      new window.page.Viewer(document.createElement("canvas"));
    } catch (e) {
      others.push((e as { code?: string }).code);
    }
    return { said, still: still !== undefined, first, again, playing: viewer.playing, others };
  });
  expect(found).toEqual({
    said: "broken",
    still: true,
    first: "crashed",
    again: "crashed",
    playing: false,
    others: ["crashed", "crashed", "crashed"],
  });
});

test("does not ask other servers for files", async ({ page }) => {
  const asked: string[] = [];
  page.on("request", (r) => asked.push(r.url()));
  const info = await page.evaluate(async () => {
    const { viewer, folder } = window.page;
    const file = await folder("data.gltf").read();
    const model = JSON.parse(new TextDecoder().decode(file));
    model.images = [{ uri: "https://example.com/a.png" }];
    return viewer.load({
      name: "a.gltf",
      read: async (name) => (name ? undefined : new TextEncoder().encode(JSON.stringify(model))),
    });
  });
  expect(info?.missing).toEqual(["https://example.com/a.png"]);
  expect(asked.filter((u) => u.includes("example.com"))).toEqual([]);
});

test("follows a server to the model, but not to the files that the model names", async ({
  page,
}) => {
  const info = await page.evaluate(() => window.page.viewer.load("moved/outside/outside.gltf"));
  const image = "images/four colors.png";
  expect(info).toMatchObject({ triangles: 2, missing: [image], redirected: [image] });
  // What the server saw. The browser also lists requests that it did not make.
  expect(await (await page.request.get("/new")).json()).toEqual(["/outside/outside.gltf"]);
});

/** Where the five squares of moves.glb are drawn, by color: x and y in the world */
const squares = (page: Page) =>
  page.evaluate(() => {
    const { viewer, colors } = window.page;
    // 12 units wide and high, seen from far away so that there is almost no perspective
    const fov = (Math.atan(6 / 1000) * 360) / Math.PI;
    viewer.setCamera({ eye: [0, 0, 1000], target: [0, 0, 0], fov, near: 900, far: 1100 });
    const step = 0.1;
    const grid: [number, number][] = [];
    const at: [number, number][] = [];
    for (let y = -2; y < 4; y += step) {
      for (let x = -5.9; x < 5.9; x += step) {
        at.push([x, y]);
        grid.push([0.5 + x / 12, 0.5 - y / 12]);
      }
    }
    const found = new Map<string, [number, number, number]>();
    colors(grid).forEach((c, i) => {
      const [sx, sy, n] = found.get(c) ?? [0, 0, 0];
      const [x, y] = at[i] ?? [0, 0];
      found.set(c, [sx + x, sy + y, n + 1]);
    });
    return Object.fromEntries([...found].map(([c, [x, y, n]]) => [c, [x / n, y / n]]));
  });

test("plays, stops and goes to a time", async ({ page }) => {
  const animations = await page.evaluate(async () => {
    const { viewer } = window.page;
    await viewer.load("moves.glb");
    return viewer.animations;
  });
  expect(animations).toEqual([
    { name: "all", duration: 2 },
    { name: "first only", duration: 1 },
  ]);
  const near = (got: number[] | undefined, [x, y]: [number, number]) => {
    expect(Math.abs((got?.[0] ?? 99) - x)).toBeLessThan(0.1);
    expect(Math.abs((got?.[1] ?? 99) - y)).toBeLessThan(0.1);
  };
  const state = () =>
    page.evaluate(() => {
      const { playing, time, animation } = window.page.viewer;
      return { playing, time, animation };
    });

  // It plays by itself.
  expect((await state()).playing).toBe(true);
  await expect.poll(async () => (await state()).time).toBeGreaterThan(0.1);

  await page.evaluate(() => {
    window.page.viewer.pause();
    window.page.viewer.seek(1.5);
  });
  expect(await state()).toEqual({ playing: false, time: 1.5, animation: 0 });
  const at = await squares(page);
  near(at["255,0,0"], [-4, 1.5]);
  near(at["0,255,0"], [-2, 2]);
  near(at["0,0,255"], [0, 2]);
  near(at["255,255,0"], [2, 0]);
  near(at["255,0,255"], [4.5, 1.5]);
  await page.waitForTimeout(100);
  expect((await state()).time).toBe(1.5);

  await page.evaluate(() => {
    window.page.viewer.play("first only");
    window.page.viewer.pause();
    window.page.viewer.seek(0.5);
  });
  expect((await state()).animation).toBe(1);
  const second = await squares(page);
  near(second["255,0,0"], [-4, 1.5]);
  near(second["0,255,0"], [-2, 0]);
});

test("looks at the place where the animation puts the model", async ({ page }) => {
  const [size, color] = await page.evaluate(async () => {
    const { viewer, colors } = window.page;
    const model = await (await fetch("data.gltf")).json();
    // One key at 0 seconds: 100 m to the side
    const bytes = new Uint8Array(new Float32Array([0, 100, 0, 0]).buffer);
    const buffer = model.buffers.push({
      uri: `data:application/octet-stream;base64,${btoa(String.fromCharCode(...bytes))}`,
      byteLength: 16,
    });
    const view = model.bufferViews.push(
      { buffer: buffer - 1, byteOffset: 0, byteLength: 4 },
      { buffer: buffer - 1, byteOffset: 4, byteLength: 12 },
    );
    const input = model.accessors.push(
      { bufferView: view - 2, componentType: 5126, count: 1, type: "SCALAR", min: [0], max: [0] },
      { bufferView: view - 1, componentType: 5126, count: 1, type: "VEC3" },
    );
    const target = { node: 0, path: "translation" };
    model.animations = [
      {
        samplers: [{ input: input - 2, output: input - 1 }],
        channels: [{ sampler: 0, target }],
      },
    ];
    const info = await viewer.load(new TextEncoder().encode(JSON.stringify(model)));
    return [info && [info.min[0], info.max[0]], colors([[0.45, 0.45]])[0]];
  });
  // The size is the one of the file.
  expect(size).toEqual([-1, 1]);
  expect(color).not.toBe(GREY);
});

test("keeps the view, the animation and the time for a new version", async ({ page }) => {
  const [before, after] = await page.evaluate(async () => {
    const { viewer } = window.page;
    await viewer.load("moves.glb");
    viewer.play("first only");
    viewer.pause();
    viewer.seek(0.25);
    viewer.rotate(0.4, 0.2);
    viewer.zoom(0.7);
    const state = () => [viewer.camera, viewer.animation, viewer.time, viewer.playing];
    const before = state();
    await viewer.load("moves.glb", { keep: true });
    return [before, state()];
  });
  expect(after).toEqual(before);
});

test("comes back after the GPU context was lost", async ({ page }) => {
  const shot = () => page.evaluate(() => window.page.viewer.toDataURL());
  const lose = () =>
    page.evaluate(async () => {
      const { viewer } = window.page;
      const context = viewer.canvas.getContext("webgl2")?.getExtension("WEBGL_lose_context");
      const event = (name: "lost" | "restored") =>
        new Promise<void>((resolve) => {
          viewer.addEventListener(name, () => resolve(), { once: true });
        });
      const [lost, restored] = [event("lost"), event("restored")];
      context?.loseContext();
      await lost;
      // The browser gives nothing back before the event is over.
      await new Promise((done) => setTimeout(done, 50));
      context?.restoreContext();
      await restored;
    });
  // The light, the room, the tone mapping and the shadows come back as well.
  await page.evaluate(() => {
    window.page.viewer.setLights({ suns: [{ from: [1, 2, 1] }] });
    window.page.viewer.setToneMapping({ exposure: 1.3 });
  });
  for (const [i, name] of [
    "ktx2.glb",
    "moves.glb",
    "bones.glb",
    "draco.glb",
    "tube.fbx",
    "tube.usdz",
    "tube.bvh",
    "splats.glb",
    "splats.ply",
  ].entries()) {
    await page.evaluate(
      async ([name, shadows, room]) => {
        const { viewer } = window.page;
        await viewer.load(name);
        viewer.setShadows(shadows ? {} : undefined);
        viewer.setEnvironment(room ? {} : undefined);
        viewer.pause();
        viewer.seek(0.5);
        viewer.setGrid({ size: 4, divisions: 4 });
        viewer.rotate(0.5, 0.1);
        const { eye, target } = viewer.camera;
        if (shadows) viewer.setCamera({ eye, target, fov: 30, near: 0.01, far: 90 });
      },
      [name, i % 2 > 0, i % 4 > 1] as const,
    );
    const before = await shot();
    await lose();
    expect(await shot(), name).toBe(before);
  }
});

/** How bright places in the scene are, seen from above and from the front */
const places = (page: Page, ...points: [number, number, number][]) =>
  page.evaluate((points) => {
    const { viewer, colors } = window.page;
    viewer.setBackground(0xffffff);
    viewer.setCamera({ eye: [0, 8, 8], target: [0, 0, 0], fov: 30, near: 0.1, far: 100 });
    const spots = points.map(([x, y, z]): [number, number] => {
      const far = (16 - y - z) * Math.SQRT1_2 * 2 * Math.tan(Math.PI / 12);
      return [0.5 + x / far, 0.5 - ((y - z) * Math.SQRT1_2) / far];
    });
    return colors(spots).map((c) => c.split(",").reduce((sum, v) => sum + Number(v) / 3, 0));
  }, points);
const SEAT: [number, number, number] = [0.3, 0.56, 0];
const FLOOR: [number, number, number] = [0, 0, 0.8];
const SUNNY: [number, number, number] = [0, 0, 1.8];
/** Low, from behind the back of the chair */
const behind = { suns: [{ intensity: 2, from: [0, 1, -1] as const }] };

test("throws shadows on the model and on the floor, only when asked", async ({ page }) => {
  await page.evaluate(async (lights) => {
    const { viewer } = window.page;
    await viewer.load("chair.glb");
    viewer.setLights(lights);
  }, behind);
  const [seat = 0, ...floor] = await places(page, SEAT, FLOOR, SUNNY);
  expect(floor).toEqual([255, 255]);
  const with_ = (shadows?: Shadows) =>
    page.evaluate((shadows) => {
      window.page.viewer.setShadows(shadows);
      return window.page.viewer.castsShadows;
    }, shadows);
  expect(await with_({})).toBe(true);
  const [dark = 0, below, sunny] = await places(page, SEAT, FLOOR, SUNNY);
  expect(dark).toBeLessThan(seat - 15);
  // A quarter of black
  expect(below).toBeCloseTo(255 * 0.75, -0.5);
  expect(sunny).toBe(255);

  await with_({ strength: 0.5, floor: { opacity: 1, color: 0xff0000 } });
  const [half = 0, red] = await places(page, SEAT, FLOOR);
  expect(half).toBeGreaterThan(dark + 5);
  expect(half).toBeLessThan(seat - 5);
  expect(red).toBe(85);
  await with_({ floor: false });
  expect(await places(page, SEAT, FLOOR)).toEqual([dark, 255]);
  // On a higher floor, the shadow is shorter.
  await with_({ floor: { y: 0.3, opacity: 1 } });
  expect(await places(page, FLOOR, [0, 0.3, 0.7])).toEqual([255, 0]);

  expect(await with_()).toBe(false);
  expect(await places(page, SEAT, FLOOR, SUNNY)).toEqual([seat, 255, 255]);
});

test("the edge of a shadow is as soft as asked", async ({ page }) => {
  await page.evaluate((lights) => {
    window.page.viewer.setLights(lights);
    return window.page.viewer.load("chair.glb");
  }, behind);
  const grey = async (blur: number) => {
    await page.evaluate(
      (blur) => window.page.viewer.setShadows({ blur, floor: { opacity: 1 } }),
      blur,
    );
    // Along the floor, over the front edge of the shadow
    const line = Array.from({ length: 60 }, (_, i): typeof FLOOR => [0.1, 0, 0.8 + i / 100]);
    return (await places(page, ...line)).filter((c) => c > 10 && c < 245).length;
  };
  const [sharp, soft, softer] = [await grey(0), await grey(0.04), await grey(0.12)];
  expect(sharp).toBeLessThan(soft);
  expect(soft).toBeLessThan(softer);
});

test("a shadow follows what is hidden, see-through or moves", async ({ page }) => {
  await page.evaluate(async (lights) => {
    const { viewer, startEditor } = window.page;
    await viewer.load("chair.glb");
    viewer.setLights(lights);
    viewer.setShadows({ floor: { y: 0 } });
    Object.assign(window, { editor: await startEditor(viewer) });
  }, behind);
  const paint = (opacity: number) =>
    page.evaluate((opacity) => {
      const { editor } = window as unknown as { editor: Editor };
      for (const m of [0, 1, 2]) editor.paint(m, { opacity }, true);
    }, opacity);
  const [dark = 0] = await places(page, FLOOR);
  expect(dark).toBeLessThan(200);
  await paint(0.6);
  expect((await places(page, FLOOR))[0]).toBe(dark);
  await paint(0.4);
  expect((await places(page, FLOOR))[0]).toBe(255);
  await paint(1);
  expect((await places(page, FLOOR))[0]).toBe(dark);
  await page.evaluate(() =>
    (window as unknown as { editor: Editor }).editor.move({ at: [0, 0, 0], by: [3, 0, 0] }),
  );
  expect((await places(page, FLOOR))[0]).toBe(255);
});

test("lights the model as told, and as at first without a word", async ({ page }) => {
  const shot = (lights?: Lights) =>
    page.evaluate((lights) => {
      window.page.viewer.setLights(lights);
      return window.page.viewer.toDataURL();
    }, lights);
  await page.evaluate(() => window.page.viewer.load("chair.glb"));
  const first = await page.evaluate(() => window.page.viewer.toDataURL());
  const sun = { color: 0xffffff, intensity: 0.8, from: [3, 5, 4] as const };
  const usual = {
    sky: { color: 0xffffff, intensity: 2.4 },
    ground: { color: 0xd8cfc0, intensity: 2.4 },
    suns: [sun],
  };
  const others: Lights[] = [
    { sky: { color: 0xff8080 } },
    { sky: { intensity: 1 } },
    { ground: { color: 0x000000 } },
    { suns: [] },
    { suns: [{ ...sun, intensity: 2 }] },
    { suns: [{ ...sun, color: 0xff0000 }] },
    { suns: [{ ...sun, from: [-3, 5, 4] }] },
    { suns: [sun, { from: [-3, 5, 4] }] },
  ];
  const shots = [];
  for (const lights of others) shots.push(await shot(lights));
  expect(new Set([first, ...shots]).size).toBe(others.length + 1);
  for (const lights of [usual, {}, undefined]) expect((await shot(lights)) === first).toBe(true);

  // Without a sun, there is nothing that throws a shadow.
  const casts = (suns: Lights["suns"]) =>
    page.evaluate((suns) => {
      const { viewer } = window.page;
      viewer.setShadows({});
      viewer.setLights({ suns });
      viewer.render();
      return viewer.castsShadows;
    }, suns);
  expect([await casts([]), await casts([sun])]).toEqual([false, true]);
});

test("takes the light and the shadows as options too", async ({ page }) => {
  const same = await page.evaluate(async (lights) => {
    const { viewer, createViewer } = window.page;
    const shadows = { floor: { opacity: 0.5 } };
    viewer.setLights(lights);
    viewer.setShadows(shadows);
    const canvas = document.body.appendChild(document.createElement("canvas"));
    const other = await createViewer(canvas, { background: 0x808080, lights, shadows });
    const shots = [];
    for (const v of [viewer, other]) {
      await v.load("chair.glb");
      shots.push(v.toDataURL({ width: 300, height: 300 }));
    }
    other.dispose();
    return [shots[0] === shots[1], other.castsShadows];
  }, behind);
  expect(same).toEqual([true, false]);
});

type RoomOnly = Omit<Environment, "image">;
const PANELS: RoomOnly = {
  color: 0x000000,
  panels: [
    { color: 0xff0000, at: [-6, 0, 0], size: [4, 4], intensity: 2 },
    { color: 0x00ff00, at: [0, 6, 0], size: [4, 4], intensity: 2 },
    { color: 0x0000ff, at: [4.2, -4.2, 0], size: [4, 4], intensity: 2 },
  ],
};

test("metal mirrors the panels of a room, and the rougher it is, the softer", async ({ page }) => {
  const [smooth = [], rough = []] = await page.evaluate(async (environment) => {
    const { viewer, colors } = window.page;
    await viewer.load("balls.glb");
    viewer.setEnvironment(environment);
    viewer.setLights({ suns: [] });
    return [-2.5, 2.5].map((x) => {
      viewer.setCamera({ eye: [x, 0, 20], target: [x, 0, 0], fov: 8, near: 0.1, far: 100 });
      const at = (m: number) => 0.5 + m / (2 * 20 * Math.tan(Math.PI / 45));
      // Where a ball turns the view to each of the panels, and then to none of them
      const spots: [number, number][] = [
        [-0.7, 0],
        [0, -0.7],
        [0.5, 0.5],
        [0, 0],
      ];
      return colors(spots.map(([x, y]) => [at(x), at(y)])).map((c) => c.split(",").map(Number));
    });
  }, PANELS);
  for (const [i, color] of smooth.slice(0, 3).entries()) {
    const others = color.filter((_, k) => k !== i);
    expect(color[i], "its own color").toBeGreaterThan(150);
    expect(Math.max(...others), "the other colors").toBeLessThan(60);
    const soft = rough[i] ?? [];
    expect(soft.indexOf(Math.max(...soft))).toBe(i);
    expect(soft[i]).toBeLessThan((color[i] ?? 0) - 50);
  }
  expect(Math.max(...(smooth[3] ?? []))).toBeLessThan(30);
  expect(Math.max(...(rough[3] ?? []))).toBeGreaterThan(Math.max(...(smooth[3] ?? [])) + 20);
});

test("in a room, only the suns stay, and a sky that is given is added", async ({ page }) => {
  const shot = (lights?: Lights, shadows?: Shadows) =>
    page.evaluate(
      ([lights, shadows]) => {
        const { viewer } = window.page;
        viewer.setLights(lights);
        viewer.setShadows(shadows);
        return [viewer.toDataURL(), viewer.castsShadows] as const;
      },
      [lights, shadows] as const,
    );
  await page.evaluate(async () => {
    await window.page.viewer.load("chair.glb");
    window.page.viewer.setEnvironment({});
  });
  const [alone] = await shot();
  const none = { intensity: 0 };
  expect((await shot({ sky: none, ground: none }))[0] === alone).toBe(true);
  const [shaded, casts] = await shot(undefined, {});
  expect(casts).toBe(true);
  const others = [
    (await shot({ suns: [] }))[0],
    (await shot({ sky: {} }))[0],
    (await shot({ ground: {} }))[0],
    shaded,
  ];
  expect(new Set([alone, ...others]).size).toBe(others.length + 1);

  const bright = async (lights: Lights) => {
    await page.evaluate((lights) => window.page.viewer.setLights(lights), lights);
    return (await places(page, SEAT))[0] ?? 0;
  };
  await page.evaluate(() => window.page.viewer.setShadows());
  expect(await bright({ sky: { intensity: 1 } })).toBeGreaterThan((await bright({})) + 10);
});

test("takes the room as an option too, and gives it back", async ({ page }) => {
  const found = await page.evaluate(async (panels) => {
    const { viewer, createViewer } = window.page;
    const size = { width: 300, height: 300 };
    const canvas = () => document.body.appendChild(document.createElement("canvas"));
    const shots: Record<string, string> = {};
    await viewer.load("balls.glb");
    const plain = viewer.toDataURL(size);
    const same: boolean[] = [];
    const rooms = { usual: {}, bright: { intensity: 2 }, bare: { panels: [] }, own: panels };
    for (const [name, environment] of Object.entries(rooms)) {
      viewer.setEnvironment(environment);
      shots[name] = viewer.toDataURL(size);
      const other = await createViewer(canvas(), { background: 0x808080, environment });
      await other.load("balls.glb");
      same.push(other.toDataURL(size) === shots[name]);
      other.dispose();
    }
    viewer.setEnvironment();
    same.push(viewer.toDataURL(size) === plain);
    return { same, different: new Set([plain, ...Object.values(shots)]).size };
  }, PANELS);
  expect(found).toEqual({ same: [true, true, true, true, true], different: 5 });
});

test("a room that is changed while the GPU context is lost is there afterwards", async ({
  page,
}) => {
  const [there, before] = await page.evaluate(async () => {
    const { viewer } = window.page;
    await viewer.load("balls.glb");
    viewer.setEnvironment({});
    const before = viewer.toDataURL();
    viewer.setEnvironment();
    const context = viewer.canvas.getContext("webgl2")?.getExtension("WEBGL_lose_context");
    const event = (name: "lost" | "restored") =>
      new Promise<void>((resolve) => {
        viewer.addEventListener(name, () => resolve(), { once: true });
      });
    const [lost, restored] = [event("lost"), event("restored")];
    context?.loseContext();
    await lost;
    viewer.setEnvironment({});
    await new Promise((done) => setTimeout(done, 50));
    context?.restoreContext();
    await restored;
    return [viewer.toDataURL(), before];
  });
  expect(there === before).toBe(true);
});

test("keeps the sky and the ground where the GPU cannot draw a room", async ({ page }) => {
  await page.addInitScript(() => {
    WebGL2RenderingContext.prototype.checkFramebufferStatus = () => 0x8cdd;
  });
  await page.goto("/");
  await page.waitForFunction(() => window.page);
  const same = await page.evaluate(async () => {
    const { viewer } = window.page;
    await viewer.load("balls.glb");
    const plain = viewer.toDataURL();
    viewer.setEnvironment({});
    const asked = viewer.toDataURL();
    viewer.setLights({});
    return [asked === plain, viewer.toDataURL() === plain];
  });
  expect(same).toEqual([true, true]);
});

const mirrors = (page: Page) =>
  page.evaluate(() => {
    const { viewer, colors } = window.page;
    viewer.setCamera({ eye: [-2.5, 0, 20], target: [-2.5, 0, 0], fov: 8, near: 0.1, far: 100 });
    const at = (m: number) => 0.5 + m / (2 * 20 * Math.tan(Math.PI / 45));
    const spots: [number, number][] = [
      [-0.7, 0],
      [0, -0.7],
      [0.7, 0],
      [0, 0.7],
      [0, 0],
    ];
    return colors(spots.map(([x, y]) => [at(x), at(y)])).map((c) =>
      c.split(",").map((v) => (Number(v) > 150 ? 1 : Number(v) < 80 ? 0 : Number(v))),
    );
  });
const SIDES = [
  [1, 0, 0],
  [0, 1, 0],
  [0, 0, 1],
  [1, 1, 0],
  [1, 1, 1],
];

test("metal mirrors an image that the page gives, each side where it is in three.js", async ({
  page,
}) => {
  await page.evaluate(async () => {
    const { viewer, sides } = window.page;
    await viewer.load("balls.glb");
    await viewer.setEnvironment({ image: sides() });
    viewer.setLights({ suns: [] });
  });
  expect(await mirrors(page)).toEqual(SIDES);
});

test("takes an image as bytes, a Blob or a URL, also as an option, with the intensity", async ({
  page,
}) => {
  await page.route("**/sides.hdr", async (route) => {
    const bytes = await page.evaluate(() => [...window.page.sides()]);
    await route.fulfill({ body: Buffer.from(bytes) });
  });
  const found = await page.evaluate(async () => {
    const { viewer, createViewer, sides } = window.page;
    const size = { width: 300, height: 300 };
    const canvas = () => document.body.appendChild(document.createElement("canvas"));
    await viewer.load("balls.glb");
    const plain = viewer.toDataURL(size);
    const blob = new Blob([sides()]);
    const url = new URL("sides.hdr", location.href);
    const shots: string[] = [];
    for (const image of [sides(), sides().buffer, blob, url, "sides.hdr"]) {
      await viewer.setEnvironment({ image });
      shots.push(viewer.toDataURL(size));
    }
    const other = await createViewer(canvas(), {
      background: 0x808080,
      environment: { image: blob },
    });
    await other.load("balls.glb");
    shots.push(other.toDataURL(size));
    other.dispose();
    await viewer.setEnvironment({ image: blob, intensity: 0.2 });
    const dim = viewer.toDataURL(size);
    viewer.setEnvironment();
    return {
      same: new Set(shots).size,
      different: new Set([plain, shots[0], dim]).size,
      removed: viewer.toDataURL(size) === plain,
    };
  });
  expect(found).toEqual({ same: 1, different: 3, removed: true });
});

test("has a reason for an image that cannot be read, and keeps the light before", async ({
  page,
}) => {
  await page.route("**/no.hdr", (route) => route.fulfill({ status: 404 }));
  const found = await page.evaluate(async () => {
    const { viewer, createViewer, sides, code } = window.page;
    await viewer.load("balls.glb");
    await viewer.setEnvironment({ image: sides() });
    const before = viewer.toDataURL();
    const failed = [];
    const images = [new TextEncoder().encode("no picture\n"), sides().subarray(0, 100), "no.hdr"];
    for (const image of images) {
      failed.push(await code(viewer.setEnvironment({ image })));
    }
    const kept = viewer.toDataURL() === before;
    const canvas = document.body.appendChild(document.createElement("canvas"));
    failed.push(await code(createViewer(canvas, { environment: { image: "no.hdr" } })));
    (await createViewer(canvas)).dispose();
    const gl = viewer.canvas.getContext("webgl2") as WebGL2RenderingContext;
    const ask = gl.getParameter.bind(gl);
    gl.getParameter = (name) => (name === gl.MAX_TEXTURE_SIZE ? 32 : ask(name));
    failed.push(await code(viewer.setEnvironment({ image: sides() })));
    window.fetch = async () =>
      new Response(new ReadableStream({ start: (c) => c.error(new TypeError("cut")) }));
    failed.push(await code(viewer.setEnvironment({ image: "cut.hdr" })));
    return { failed, kept };
  });
  expect(found).toEqual({
    failed: ["format", "truncated", "read", "read", "too-large", "read"],
    kept: true,
  });
});

test("the later environment wins while an image is read", async ({ page }) => {
  let answer = () => {};
  const held = new Promise<void>((resolve) => {
    answer = resolve;
  });
  await page.route("**/late.hdr", async (route) => {
    await held;
    await route.fulfill({ body: "#?RADIANCE\n\n-Y 1 +X 1\n    " });
  });
  await page.evaluate(async () => {
    const { viewer, sides } = window.page;
    await viewer.load("balls.glb");
    viewer.setLights({ suns: [] });
    const first = viewer.setEnvironment({ image: "late.hdr" });
    await viewer.setEnvironment({ image: sides() });
    Object.assign(window, { first });
  });
  expect(await mirrors(page)).toEqual(SIDES);
  answer();
  await page.evaluate(() => (window as unknown as { first: Promise<void> }).first);
  expect(await mirrors(page)).toEqual(SIDES);
});

test("an image is there after the GPU context was lost", async ({ page }) => {
  const same = await page.evaluate(async () => {
    const { viewer, sides } = window.page;
    await viewer.load("balls.glb");
    await viewer.setEnvironment({ image: sides() });
    const before = viewer.toDataURL();
    const context = viewer.canvas.getContext("webgl2")?.getExtension("WEBGL_lose_context");
    const event = (name: "lost" | "restored") =>
      new Promise<void>((resolve) => {
        viewer.addEventListener(name, () => resolve(), { once: true });
      });
    const [lost, restored] = [event("lost"), event("restored")];
    context?.loseContext();
    await lost;
    await new Promise((done) => setTimeout(done, 50));
    context?.restoreContext();
    await restored;
    return viewer.toDataURL() === before;
  });
  expect(same).toBe(true);
});

const loadCoat = (page: Page, without?: { material: number; only?: "clearcoatNormalTexture" }) =>
  page.evaluate(async (without) => {
    const glb = await window.page.changed("coat.glb", (json) => {
      if (!without) return;
      const material = json.materials[without.material];
      if (without.only) delete material.extensions.KHR_materials_clearcoat[without.only];
      else delete material.extensions;
    });
    return window.page.viewer.load(glb, { name: "coat.glb" });
  }, without);

const onBall = (page: Page, ball: number, spots: [number, number][]) =>
  page.evaluate(
    ([ball, spots]) => {
      const { viewer, colors } = window.page;
      const x = (ball - 2.5) * 2.5;
      viewer.setCamera({ eye: [x, 0, 20], target: [x, 0, 0], fov: 8, near: 0.1, far: 100 });
      const at = (m: number) => 0.5 + m / (2 * 20 * Math.tan(Math.PI / 45));
      return {
        colors: colors(spots.map(([x, y]) => [at(x), at(y)])).map((c) => c.split(",").map(Number)),
        shot: viewer.toDataURL(),
      };
    },
    [ball, spots] as const,
  );

const [GLOSS, SATIN, OFF, STRENGTH_MAP, ROUGHNESS_MAP, NORMAL_MAP] = [0, 1, 2, 3, 4, 5];
const MIRRORED: [number, number][] = [
  [-0.7, 0],
  [0, -0.7],
  [0.5, 0.5],
  [0, 0],
];
const BRIGHT_PANELS: RoomOnly = {
  ...PANELS,
  panels: PANELS.panels?.map((p) => ({ ...p, intensity: 8 })),
};
const inBrightRoom = (page: Page) =>
  page.evaluate((environment) => {
    window.page.viewer.setEnvironment(environment);
    window.page.viewer.setLights({ suns: [] });
  }, BRIGHT_PANELS);

test("a clear coat mirrors the room sharply, and a coat of strength 0 is none", async ({
  page,
}) => {
  const info = await loadCoat(page);
  expect(info.ignored).toEqual([]);
  await inBrightRoom(page);
  const gloss = (await onBall(page, GLOSS, MIRRORED)).colors;
  const satin = (await onBall(page, SATIN, MIRRORED)).colors;
  for (const i of [0, 1, 2]) {
    const color = gloss[i] ?? [];
    expect(color[i], "its own color").toBeGreaterThan(100);
    expect(Math.max(...color.filter((_, k) => k !== i)), "the other colors").toBeLessThan(40);
    expect(satin[i]?.[i], "softer on a rougher coat").toBeLessThan((color[i] ?? 0) - 30);
  }
  expect(Math.max(...(gloss[3] ?? []))).toBeLessThan(40);

  const off = (await onBall(page, OFF, MIRRORED)).shot;
  await loadCoat(page, { material: OFF });
  expect((await onBall(page, OFF, MIRRORED)).shot === off).toBe(true);
});

test("the maps of a clear coat work where they say, and its normal map only on the coat", async ({
  page,
}) => {
  await loadCoat(page);
  await inBrightRoom(page);
  const gloss = (await onBall(page, GLOSS, MIRRORED)).colors;
  const [, above = [], below = []] = (await onBall(page, STRENGTH_MAP, MIRRORED)).colors;
  expect(above[1]).toBeGreaterThan(100);
  expect(below[2]).toBeLessThan(30);
  const [, sharp = [], soft = []] = (await onBall(page, ROUGHNESS_MAP, MIRRORED)).colors;
  expect(sharp[1]).toBeGreaterThan((gloss[1]?.[1] ?? 255) - 20);
  expect(soft[2]).toBeLessThan((gloss[2]?.[2] ?? 0) - 40);

  const spots: [number, number][] = [
    [-0.7, 0],
    [0, -0.7],
    [0, -0.26],
  ];
  const leaning = (await onBall(page, NORMAL_MAP, spots)).colors;
  await loadCoat(page, { material: NORMAL_MAP, only: "clearcoatNormalTexture" });
  const flat = (await onBall(page, NORMAL_MAP, spots)).colors;
  expect(Math.abs((leaning[0]?.[0] ?? 0) - (flat[0]?.[0] ?? 99))).toBeLessThan(8);
  expect(flat[1]?.[1]).toBeGreaterThan(100);
  expect(leaning[1]?.[1]).toBeLessThan((flat[1]?.[1] ?? 0) - 60);
  expect(flat[2]?.[1]).toBeLessThan(30);
  expect(leaning[2]?.[1]).toBeGreaterThan(100);
});

test("a clear coat shows the point of a sun also without a room", async ({ page }) => {
  const spot: [number, number][] = [[0.24, -0.4]];
  const lit = async () => {
    await page.evaluate(() => {
      window.page.viewer.setLights({ suns: [{ intensity: 3, from: [3, 5, 4] }] });
    });
    return (await onBall(page, SATIN, spot)).colors[0]?.[1] ?? 0;
  };
  await loadCoat(page);
  const coated = await lit();
  await loadCoat(page, { material: SATIN });
  expect(coated).toBeGreaterThan((await lit()) + 30);
});

const PANES = ["thin", "thick", "rough", "tinted", "transmission map", "not bending"] as const;
type Pane = (typeof PANES)[number];
type Spot = [number, number];
/** The middle of the first seven stripes behind each pane, in meters from the middle of the pane */
const STRIPES = [-0.875, -0.625, -0.375, -0.125, 0.125, 0.375, 0.625];
const ORDER = [RED, GREEN, BLUE, WHITE];

/**
 * The colors at points of the stripes behind a pane, or rather where these points would be without
 * the pane. Seen from the front, or from 45 degrees at the right.
 */
const through = (page: Page, pane: Pane, spots: Spot[], side = false) =>
  page.evaluate(
    ([pane, spots, side]) => {
      const { viewer, colors } = window.page;
      const [x, away] = [pane * 4, 30];
      const eye = [side ? x + away : x, 0, away - 0.25] as const;
      viewer.setCamera({ eye, target: [x, 0, -0.25], fov: 6, near: 1, far: 100 });
      const { width, height } = viewer.canvas;
      const points = spots.map(([px, py]): Spot => {
        const across = side ? px * Math.SQRT1_2 : px;
        const depth = side ? away * Math.SQRT2 - across : away;
        const scale = 0.5 / (depth * Math.tan(Math.PI / 60));
        return [0.5 + (across * scale * height) / width, 0.5 - py * scale];
      });
      return colors(points).map((c) => c.split(",").map(Number));
    },
    [PANES.indexOf(pane), spots, side] as const,
  );

/** Glass mirrors light as well. Without any light, only what goes through is left. */
const loadGlass = (page: Page) =>
  page.evaluate(() => {
    const { viewer } = window.page;
    viewer.setLights({ sky: { intensity: 0 }, ground: { intensity: 0 }, suns: [] });
    return viewer.load("glass.glb", { waitForImages: true });
  });
const isLike = (color: number[] | undefined, other: string | undefined, by: number) =>
  Math.max(...(other ?? "").split(",").map((v, i) => Math.abs(+v - (color?.[i] ?? 999)))) <= by;

test("shows through glass what is behind it, and moved when the glass is thick", async ({
  page,
}) => {
  expect((await loadGlass(page)).ignored).toEqual([]);
  const seen = async (pane: Pane, side: boolean, by: number) => {
    const spots = STRIPES.slice(1, 6).map((x): Spot => [x, 0.5]);
    const found = await through(page, pane, spots, side);
    return found.map((c) => ORDER.findIndex((stripe) => isLike(c, stripe, by)));
  };
  // Glass mirrors 4 %, and a little more from the side.
  expect(await seen("thin", false, 10)).toEqual([1, 2, 3, 0, 1]);
  expect(await seen("thin", true, 20)).toEqual([1, 2, 3, 0, 1]);
  expect(await seen("thick", true, 20)).toEqual([2, 3, 0, 1, 2]);
  // With an index of refraction of 1, light goes straight on, and is not scattered by rough glass.
  expect(await seen("not bending", true, 20)).toEqual([1, 2, 3, 0, 1]);
});

test("rough glass blurs what is behind it", async ({ page }) => {
  await loadGlass(page);
  /** How much more green there is on the white stripe than on the blue one beside it */
  const apart = async (pane: Pane) => {
    const [blue, white] = await through(page, pane, [
      [-0.375, 0.5],
      [-0.125, 0.5],
    ]);
    return (white?.[1] ?? 0) - (blue?.[1] ?? 0);
  };
  expect(await apart("thin")).toBeGreaterThan(230);
  expect(await apart("rough")).toBeLessThan(120);
});

test("tinted glass is darker where it is thicker, and light goes through only where the map says", async ({
  page,
}) => {
  await loadGlass(page);
  const WHITE_STRIPE: Spot[] = [
    [-0.125, 0.5],
    [-0.125, -0.5],
  ];
  // Its map makes it a quarter as thick above.
  const [thin = [], thick = []] = await through(page, "tinted", WHITE_STRIPE);
  const [above, below] = await through(page, "transmission map", WHITE_STRIPE);
  expect(thick[1]).toBeGreaterThan(90);
  expect(thin[1]).toBeGreaterThan((thick[1] ?? 0) + 40);
  for (const [r = 0, g = 0] of [thick, thin]) expect(r).toBeGreaterThan(g + 30);
  expect(isLike(above, WHITE, 10), `${above}`).toBe(true);
  expect(isLike(below, "0,0,0", 2), `${below}`).toBe(true);
});

test("tone mapping counts once for what is seen through glass", async ({ page }) => {
  await loadGlass(page);
  await page.evaluate(() => window.page.viewer.setToneMapping({ type: "linear", exposure: 0.5 }));
  const [white] = await through(page, "thin", [[-0.125, 0.5]]);
  // 96 % of half of the light
  const once = 255 * (1.055 * 0.48 ** (1 / 2.4) - 0.055);
  expect(isLike(white, [once, once, once].join(), 3), `${white}, not ${once}`).toBe(true);
});

test("glass works on a canvas without a background", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const { createViewer, changed } = window.page;
    const canvas = document.body.appendChild(document.createElement("canvas"));
    canvas.style.cssText = "width: 300px; height: 300px";
    const viewer = await createViewer(canvas, {
      lights: { sky: { intensity: 0 }, ground: { intensity: 0 }, suns: [] },
    });
    viewer.resize(300, 300);
    const without = await changed("glass.glb", (json) => {
      json.scenes[0].nodes = json.scenes[0].nodes.filter((_: number, i: number) => i % 2 === 0);
    });
    const half = await changed("glass.glb", (json) => {
      json.scenes[0].nodes = [6];
      json.materials[3].alphaMode = "BLEND";
      json.materials[3].pbrMetallicRoughness.baseColorFactor = [1, 1, 1, 0.5];
    });
    /** The middle of the white stripe, or of where it would be: on a white and on a dark page */
    const at = (pane: number) => {
      const x = pane * 4 - 0.125;
      viewer.setCamera({ eye: [x, 0.5, 30], target: [x, 0.5, 0], fov: 6, near: 1, far: 100 });
      return ["#ffffff", "#404040"].map((color) => {
        const copy = Object.assign(document.createElement("canvas"), { width: 300, height: 300 });
        const context = copy.getContext("2d") as CanvasRenderingContext2D;
        context.fillStyle = color;
        context.fillRect(0, 0, 300, 300);
        viewer.render();
        context.drawImage(canvas, 0, 0);
        return [...context.getImageData(150, 150, 1, 1).data.slice(0, 3)];
      });
    };
    const all = [];
    for (const model of ["glass.glb", without, half]) {
      await viewer.load(model, { name: "glass.glb", waitForImages: true });
      all.push({ thin: at(0), tinted: at(3) });
    }
    viewer.dispose();
    canvas.remove();
    return all;
  });
  const [stripes, empty, half] = found;
  // In front of something, the page does not count.
  expect(stripes?.thin[0]).toEqual(stripes?.thin[1]);
  expect(isLike(stripes?.thin[0], WHITE, 10)).toBe(true);
  expect(stripes?.tinted[0]).toEqual(stripes?.tinted[1]);
  // In front of nothing, the page is seen, and the tint is as in front of white.
  expect(isLike(empty?.thin[0], WHITE, 10), `${empty?.thin[0]}`).toBe(true);
  expect(isLike(empty?.thin[1], "64,64,64", 10), `${empty?.thin[1]}`).toBe(true);
  expect(isLike(empty?.tinted[0], stripes?.tinted[0]?.join(), 3), `${empty?.tinted[0]}`).toBe(true);
  const [r = 0, g = 0] = empty?.tinted[1] ?? [];
  expect(r).toBeGreaterThan(g + 30);
  // Glass that is half there is halfway between the page and the glass.
  for (const [i, page] of [255, 64].entries()) {
    const middle = empty?.tinted[i]?.map((v) => (v + page) / 2).join();
    expect(isLike(half?.tinted[i], middle, 3), `${half?.tinted[i]}, not ${middle}`).toBe(true);
  }
});

test("glass is there after another size and after the GPU context was lost", async ({ page }) => {
  const same = await page.evaluate(async () => {
    const { viewer, createViewer } = window.page;
    const small = { width: 320, height: 200 };
    await viewer.load("glass.glb", { waitForImages: true });
    const before = viewer.toDataURL();
    const canvas = document.body.appendChild(document.createElement("canvas"));
    const other = await createViewer(canvas, { background: 0x808080 });
    await other.load("glass.glb", { waitForImages: true });
    const resized = other.toDataURL(small) === viewer.toDataURL(small);
    other.dispose();
    const back = viewer.toDataURL() === before;
    const context = viewer.canvas.getContext("webgl2")?.getExtension("WEBGL_lose_context");
    const event = (name: "lost" | "restored") =>
      new Promise<void>((resolve) => {
        viewer.addEventListener(name, () => resolve(), { once: true });
      });
    const [lost, restored] = [event("lost"), event("restored")];
    context?.loseContext();
    await lost;
    await new Promise((done) => setTimeout(done, 50));
    context?.restoreContext();
    await restored;
    return [resized, back, viewer.toDataURL() === before];
  });
  expect(same).toEqual([true, true, true]);
});

test("names the materials that it does not draw, and none of glass", async ({ page }) => {
  const others = ["dispersion", "diffuse_transmission", "iridescence", "sheen", "anisotropy"]
    .concat("specular")
    .map((name) => `KHR_materials_${name}`);
  const ignored = await page.evaluate(async (others) => {
    const { viewer, changed } = window.page;
    const glb = await changed("glass.glb", (json) => json.extensionsUsed.push(...others));
    return (await viewer.load(glb, { name: "glass.glb" })).ignored;
  }, others);
  for (const name of others) expect(ignored.join()).toContain(name);
  expect(ignored).toHaveLength(others.length);
});

test("glass throws the same shadow as any other shape", async ({ page }) => {
  const dark = [];
  for (const glass of [false, true]) {
    await page.evaluate(
      async ([glass, lights]) => {
        const { viewer, changed } = window.page;
        const glb = await changed("chair.glb", (json) => {
          for (const m of glass ? json.materials : [])
            m.extensions = { KHR_materials_transmission: { transmissionFactor: 1 } };
        });
        await viewer.load(glb, { name: "chair.glb" });
        viewer.setLights(lights);
        viewer.setShadows({ floor: { y: 0 } });
      },
      [glass, behind] as const,
    );
    dark.push(...(await places(page, FLOOR)));
  }
  expect(dark[0]).toBeLessThan(200);
  expect(dark[1]).toBe(dark[0]);
});

test("a splat in front of glass is seen, and one behind it is not", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const { viewer, changed, colors } = window.page;
    viewer.setLights({ sky: { intensity: 0 }, ground: { intensity: 0 }, suns: [] });
    const at = [];
    for (const z of [0.1, -0.1]) {
      const glb = await changed("glass.glb", (json) => {
        // Place, turn, size, opacity and color of one red splat
        const color = [1, 0, 0].map((v) => (v - 0.5) / 0.28209479177387814);
        const numbers = [-0.125, 0.5, z, 0, 0, 0, 1, 0.05, 0.05, 0.01, 1, ...color];
        const bytes = new Uint8Array(new Float32Array(numbers).buffer);
        const uri = `data:application/octet-stream;base64,${btoa(String.fromCharCode(...bytes))}`;
        const buffer = json.buffers.push({ byteLength: bytes.length, uri }) - 1;
        const attributes: Record<string, number> = {};
        let byteOffset = 0;
        for (const [name, type, count] of [
          ["POSITION", "VEC3", 3],
          ["KHR_gaussian_splatting:ROTATION", "VEC4", 4],
          ["KHR_gaussian_splatting:SCALE", "VEC3", 3],
          ["KHR_gaussian_splatting:OPACITY", "SCALAR", 1],
          ["KHR_gaussian_splatting:SH_DEGREE_0_COEF_0", "VEC3", 3],
        ] as const) {
          const view = { buffer, byteOffset, byteLength: 4 * count };
          const bufferView = json.bufferViews.push(view) - 1;
          const place = numbers.slice(0, 3);
          const ends = name === "POSITION" ? { min: place, max: place } : {};
          const accessor = { bufferView, componentType: 5126, count: 1, type, ...ends };
          attributes[name] = json.accessors.push(accessor) - 1;
          byteOffset += 4 * count;
        }
        const kind = { kernel: "ellipse", colorSpace: "srgb_rec709_display" };
        const extensions = { KHR_gaussian_splatting: kind };
        json.extensionsUsed.push("KHR_gaussian_splatting");
        const mesh = json.meshes.push({ primitives: [{ mode: 0, attributes, extensions }] }) - 1;
        json.scenes[0].nodes.push(json.nodes.push({ mesh }) - 1);
      });
      await viewer.load(glb, { name: "glass.glb", waitForImages: true });
      const eye = [-0.125, 0.5, 30] as const;
      viewer.setCamera({ eye, target: [-0.125, 0.5, 0], fov: 6, near: 1, far: 100 });
      at.push(...colors([[0.5, 0.5]]));
    }
    return { at, error: viewer.canvas.getContext("webgl2")?.getError() };
  });
  const [before, behind] = found.at.map((c) => c.split(",").map(Number));
  expect(isLike(before, RED, 12), `${before}`).toBe(true);
  expect(isLike(behind, WHITE, 12), `${behind}`).toBe(true);
  expect(found.error).toBe(0);
});

/** The colors that three.js makes of light, by its own formulas */
function toned(light: number[], { type = "neutral", exposure = 1 }: ToneMapping): number[] {
  let c = light.map((v) => v * exposure);
  if (type === "neutral") {
    const x = Math.min(...c);
    const offset = x < 0.08 ? x - 6.25 * x * x : 0.04;
    c = c.map((v) => v - offset);
    const start = 0.8 - 0.04;
    const peak = Math.max(...c);
    if (peak >= start) {
      const d = 1 - start;
      const newPeak = 1 - (d * d) / (peak + d - start);
      const g = 1 - 1 / (0.15 * (peak - newPeak) + 1);
      c = c.map((v) => ((v * newPeak) / peak) * (1 - g) + newPeak * g);
    }
  }
  return c.map((v) => {
    const s = v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055;
    return 255 * Math.min(1, Math.max(0, s));
  });
}

test("makes the colors of three.js out of the light, only when asked", async ({ page }) => {
  await page.evaluate(() => window.page.viewer.load("quad.glb"));
  const set = (tone?: ToneMapping) =>
    page.evaluate((tone) => window.page.viewer.setToneMapping(tone), tone);
  const lights = [
    [1, 0, 0],
    [0, 1, 0],
    [0, 0, 1],
    [1, 1, 1],
  ];
  for (const tone of [
    {},
    { exposure: 0.05 },
    { exposure: 0.5 },
    { type: "neutral", exposure: 1.08 },
    { exposure: 6 },
    { type: "linear" },
    { type: "linear", exposure: 0.4 },
    { type: "linear", exposure: 3 },
  ] as const) {
    await set(tone);
    const colors = (await quarters(page)).map((c) => c.split(",").map(Number));
    const background = colors.pop();
    expect(background?.join()).toBe(GREY);
    for (const [i, light] of lights.entries()) {
      const what = `${JSON.stringify(tone)} ${light}`;
      const most = Math.max(
        ...toned(light, tone).map((v, k) => Math.abs(v - (colors[i]?.[k] ?? 0))),
      );
      expect(most, what).toBeLessThan(1.5);
    }
  }
  await set();
  expect(await quarters(page)).toEqual([RED, GREEN, BLUE, WHITE, GREY]);
});

test("with the neutral tone mapping, a bright surface keeps its shades", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const { viewer, createViewer } = window.page;
    const lights = { sky: { intensity: 4 }, suns: [{ intensity: 3, from: [0, 1, 0] as const }] };
    const toneMapping = { type: "neutral", exposure: 1.08 } as const;
    await viewer.load("chair.glb");
    const size = { width: 300, height: 300 };
    const plain = viewer.toDataURL(size);
    viewer.setLights(lights);
    const cut = viewer.toDataURL(size);
    viewer.setToneMapping(toneMapping);
    const whole = viewer.toDataURL(size);
    const canvas = document.body.appendChild(document.createElement("canvas"));
    const other = await createViewer(canvas, { background: 0x808080, lights, toneMapping });
    await other.load("chair.glb");
    const option = other.toDataURL(size);
    other.dispose();
    viewer.setToneMapping();
    const without = viewer.toDataURL(size);
    viewer.setLights();
    const clipped = async (url: string) => {
      const image = await createImageBitmap(await (await fetch(url)).blob());
      const context = new OffscreenCanvas(300, 300).getContext("2d");
      context?.drawImage(image, 0, 0);
      const data = context?.getImageData(0, 0, 300, 300).data ?? [];
      let count = 0;
      for (let k = 0; k < data.length; k += 4)
        if (Math.max(data[k] ?? 0, data[k + 1] ?? 0, data[k + 2] ?? 0) === 255) count++;
      return count;
    };
    return {
      clipped: [await clipped(cut), await clipped(whole)],
      same: [option === whole, without === cut, viewer.toDataURL(size) === plain],
    };
  });
  expect(found.clipped[0]).toBeGreaterThan(100);
  expect(found.clipped[1]).toBe(0);
  expect(found.same).toEqual([true, true, true]);
});

for (const [what, broken] of [
  [
    "a map of depths",
    () => {
      WebGL2RenderingContext.prototype.checkFramebufferStatus = () => 0x8cdd;
    },
  ],
  [
    "the shader",
    () => {
      const { shaderSource } = WebGL2RenderingContext.prototype;
      WebGL2RenderingContext.prototype.shaderSource = function (shader, source) {
        shaderSource.call(this, shader, source.replace("#define SHADOW\n", "#define SHADOW\n?"));
      };
    },
  ],
] as const) {
  test(`shows the model without shadows where the GPU cannot do ${what}`, async ({ page }) => {
    await page.addInitScript(broken);
    await page.goto("/");
    await page.waitForFunction(() => window.page);
    const [plain, asked, casts] = await page.evaluate(async () => {
      const { viewer } = window.page;
      await viewer.load("chair.glb");
      const plain = viewer.toDataURL();
      viewer.setShadows({});
      return [plain, viewer.toDataURL(), viewer.castsShadows];
    });
    expect(casts).toBe(false);
    expect(asked === plain).toBe(true);
  });
}

test("keeps the shadows when something else fails", async ({ page }) => {
  const casts = await page.evaluate(async () => {
    const { viewer } = window.page;
    await viewer.load("chair.glb");
    const { shaderSource } = WebGL2RenderingContext.prototype;
    WebGL2RenderingContext.prototype.shaderSource = function (shader, source) {
      shaderSource.call(this, shader, `${source}?`);
    };
    viewer.setShadows({});
    let failed = false;
    try {
      viewer.render();
    } catch {
      failed = true;
    }
    WebGL2RenderingContext.prototype.shaderSource = shaderSource;
    viewer.render();
    return [failed, viewer.castsShadows];
  });
  expect(casts).toEqual([true, true]);
});

test("the mouse and the keys move the camera", async ({ page }) => {
  await page.evaluate(() => window.page.viewer.load("quad.glb"));
  const canvas = page.locator("canvas");
  const box = await canvas.boundingBox();
  if (!box) throw new Error("no canvas");
  const [x, y] = [box.x + 100, box.y + 100];
  const camera = () => page.evaluate(() => window.page.viewer.camera);
  const drag = async (button: "left" | "right") => {
    await page.mouse.move(x, y);
    await page.mouse.down({ button });
    await page.mouse.move(x + 40, y + 10);
    await page.mouse.up({ button });
  };
  const start = await camera();
  await drag("left");
  const turned = await camera();
  expect(turned.target).toEqual(start.target);
  expect(turned.eye).not.toEqual(start.eye);
  await drag("right");
  expect((await camera()).target).not.toEqual(start.target);
  await canvas.press("f");
  expect((await camera()).target).toEqual(start.target);
  await canvas.press("Shift+ArrowRight");
  expect((await camera()).target).not.toEqual(start.target);
  const far = (c: { eye: readonly number[] }) => Math.hypot(...c.eye);
  await canvas.press("f");
  const fitted = far(await camera());
  await page.mouse.wheel(0, -200);
  await expect.poll(async () => far(await camera())).toBeLessThan(fitted);
});

test("draws every frame with the camera that it was given, also before the images are there", async ({
  page,
}) => {
  const camera = { eye: [1, 2, 6], target: [0, 0.5, 0], fov: 30, near: 0.5, far: 50 };
  const other = { ...camera, eye: [-3, 1, 5] };
  const frames = await page.evaluate(
    async ([camera, other]) => {
      const { Viewer, createViewer, folder } = window.page;
      const canvas = document.body.appendChild(document.createElement("canvas"));
      canvas.style.cssText = "position: fixed; inset: 0; width: 120px; height: 90px";
      const frames: { shown: boolean; camera: CameraState }[] = [];
      const tell = Viewer.prototype.dispatchEvent;
      Viewer.prototype.dispatchEvent = function (this: Viewer, e: Event) {
        if (e.type === "render" && this.canvas === canvas)
          frames.push({ shown: this.info !== undefined, camera: this.camera });
        return tell.call(this, e);
      };
      const open = async (viewer: Viewer, options?: { camera: CameraState }) => {
        const from = folder("outside/outside.gltf");
        const image = Promise.withResolvers<void>();
        const read = async (name?: string) => {
          if (name?.endsWith(".png")) await image.promise;
          return from.read(name);
        };
        const start = frames.length;
        const loading = viewer.load({ name: "outside.gltf", read }, options);
        await new Promise<void>((done) => {
          const wait = () => (viewer.info ? done() : requestAnimationFrame(wait));
          wait();
        });
        for (let i = 0; i < 3; i++) await new Promise(requestAnimationFrame);
        image.resolve();
        await loading;
        await new Promise(requestAnimationFrame);
        return frames.slice(start);
      };
      const viewer = await createViewer(canvas, { camera });
      const empty = [...frames];
      const first = await open(viewer);
      const own = await open(viewer, { camera: other });
      viewer.dispose();
      return { empty, first, own };
    },
    [camera, other] as const,
  );
  expect(frames.empty.length).toBeGreaterThan(0);
  for (const f of [...frames.empty, ...frames.first]) expect(f.camera).toEqual(camera);
  expect(frames.first.filter((f) => f.shown).length).toBeGreaterThan(0);
  const change = frames.own.findIndex((f) => f.camera.eye[0] !== camera.eye[0]);
  for (const f of frames.own.slice(0, change)) expect(f.camera).toEqual(camera);
  for (const f of frames.own.slice(change)) expect(f.camera).toEqual(other);
});

for (const waitForImages of [false, true]) {
  const what = waitForImages ? "never shows a surface without its image" : "shows the shape first";
  test(`${what}, ${waitForImages ? "when" : "unless"} it is told to wait`, async ({ page }) => {
    const seen = await page.evaluate(async (waitForImages) => {
      const { createViewer, folder } = window.page;
      const canvas = document.body.appendChild(document.createElement("canvas"));
      canvas.style.cssText = "position: fixed; inset: 0; width: 100px; height: 100px";
      const camera = { eye: [0, 0, 4], target: [0, 0, 0], fov: 45, near: 0.1, far: 100 };
      const viewer = await createViewer(canvas, { background: 0x808080, camera });
      const copy = new OffscreenCanvas(100, 100).getContext("2d", { willReadFrequently: true });
      // The red quarter of the image, in every frame
      const frames: string[] = [];
      viewer.addEventListener("render", () => {
        copy?.drawImage(canvas, 0, 0, 100, 100);
        frames.push([...(copy?.getImageData(35, 35, 1, 1).data ?? [])].slice(0, 3).join());
      });
      viewer.addEventListener("play", () => viewer.render());
      const wait = async (frames: number) => {
        for (let i = 0; i < frames; i++) await new Promise(requestAnimationFrame);
      };
      const load = async (name: string, end: string) => {
        const from = folder(name);
        const image = Promise.withResolvers<void>();
        const asked = Promise.withResolvers<void>();
        const read = async (file?: string) => {
          if (file?.endsWith(end)) {
            asked.resolve();
            await image.promise;
          }
          return from.read(file);
        };
        const file = name.split("/").at(-1) ?? "";
        const loading = viewer.load({ name: file, read }, { waitForImages });
        await asked.promise;
        await wait(3);
        viewer.toDataURL();
        await viewer.toBlob();
        image.resolve();
        const info = await loading;
        await wait(2);
        return info.images.map((i) => i.state);
      };
      const states = await load("outside/outside.gltf", ".png");
      const first = frames.splice(0);

      const context = canvas.getContext("webgl2")?.getExtension("WEBGL_lose_context");
      const event = (name: "lost" | "restored") =>
        new Promise((done) => viewer.addEventListener(name, done, { once: true }));
      const [lost, restored] = [event("lost"), event("restored")];
      context?.loseContext();
      await lost;
      await new Promise((done) => setTimeout(done, 50));
      context?.restoreContext();
      await restored;
      await wait(2);
      const again = frames.splice(0);
      viewer.dispose();
      return { states, first, again };
    }, waitForImages);
    expect(seen.states).toEqual(["shown"]);
    for (const frames of [seen.first, seen.again]) {
      expect(frames.at(-1)).toBe(RED);
      if (waitForImages) expect(new Set([GREY, RED, ...frames]).size, `${frames}`).toBe(2);
    }
    if (!waitForImages) expect(seen.first).toContain(WHITE);
  });
}

test("while it waits for the images, the model before stays", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const { viewer, folder, code } = window.page;
    const waitForImages = true;
    await viewer.load("moves.glb", { waitForImages });
    const before = viewer.info;
    const from = folder("outside/outside.gltf");
    let asked = Promise.withResolvers<void>();
    const read = (name?: string) => {
      if (!name?.endsWith(".png")) return from.read(name);
      asked.resolve();
      return new Promise<undefined>(() => {});
    };
    const out: unknown[] = [];
    const stop = new AbortController();
    const stopped = code(
      viewer.load({ name: "outside.gltf", read }, { waitForImages, signal: stop.signal }),
    );
    await asked.promise;
    stop.abort();
    out.push(await stopped, viewer.info === before);
    asked = Promise.withResolvers<void>();
    const overtaken = code(viewer.load({ name: "outside.gltf", read }, { waitForImages }));
    await asked.promise;
    out.push(viewer.info === before);
    const next = await viewer.load("ktx2.glb", { waitForImages });
    out.push(next.images[0]?.state, await overtaken);
    // An image that is not there does not keep the model from being shown.
    const hidden = folder("outside/outside.gltf", ["images/four colors.png"]);
    const without = await viewer.load(hidden, { waitForImages });
    out.push(without.images[0]?.state, without.missing);
    return out;
  });
  const aborted = expect.stringContaining("AbortError");
  const missing = ["missing", ["images/four colors.png"]];
  expect(found).toEqual([aborted, true, true, "shown", aborted, ...missing]);
});

test("starts an animation at a time", async ({ page }) => {
  const found = await page.evaluate(async () => {
    const { viewer } = window.page;
    const state = () => [viewer.time, viewer.playing];
    const out: unknown[] = [];
    // Until the first frame, no time has passed.
    for (const options of [
      { time: 1.5, autoplay: false },
      { time: 1.5 },
      { time: 9, autoplay: false },
      { time: -1, autoplay: false },
      { autoplay: false },
    ]) {
      let first: unknown;
      const started = () => {
        first = state();
      };
      viewer.addEventListener("play", started, { once: true });
      await viewer.load("moves.glb", options);
      out.push(first);
    }
    viewer.seek(0.5);
    await viewer.load("moves.glb", { keep: true });
    out.push(state());
    await viewer.load("moves.glb", { keep: true, time: 1.5 });
    out.push(state());
    return out;
  });
  const times = [1.5, 1.5, 2, 0, 0, 0.5, 1.5];
  expect(found).toEqual(times.map((time, i) => [time, i === 1]));
  const at = await squares(page);
  expect(at["255,0,0"]?.[1]).toBeCloseTo(1.5, 0);
  expect(at["0,255,0"]?.[1]).toBeCloseTo(2, 0);
});

const side = ({ eye, target }: CameraState) => {
  const [x = 0, y = 0, z = 0] = eye.map((v, i) => v - (target[i] ?? 0));
  return { yaw: Math.atan2(x, z), pitch: Math.asin(y / Math.hypot(x, y, z)) };
};

test("looks at the whole model from a side, and goes on from a camera that was set", async ({
  page,
}) => {
  const seen = await page.evaluate(async () => {
    const { viewer } = window.page;
    const far = ({ eye, target }: CameraState) =>
      Math.hypot(...eye.map((v, i) => v - (target[i] ?? 0)));
    await viewer.load("chair.glb");
    const usual = viewer.camera;
    await viewer.load("chair.glb", { camera: { yaw: -1, pitch: 0.2 } });
    const side = viewer.camera;
    const set = { eye: [0, 3, 4], target: [0, 0, 0], fov: 30, near: 0.1, far: 100 };
    viewer.setCamera(set);
    viewer.rotate(0.25, 0);
    const turned = viewer.camera;
    await viewer.load("chair.glb", { keep: true });
    return { usual: far(usual), side, far: far(side), turned, kept: viewer.camera };
  });
  expect(side(seen.side).yaw).toBeCloseTo(-1);
  expect(side(seen.side).pitch).toBeCloseTo(0.2);
  expect(seen.far).toBeCloseTo(seen.usual);
  expect(side(seen.turned).yaw).toBeCloseTo(0.25);
  expect(side(seen.turned).pitch).toBeCloseTo(Math.asin(0.6));
  expect(Math.hypot(...seen.turned.eye)).toBeCloseTo(5);
  expect(seen.turned.fov).toBe(30);
  expect(seen.kept).toEqual(seen.turned);
});

test("the controls keep to their limits, and have other keys", async ({ page }) => {
  const viewer = await page.evaluateHandle(async () => {
    const canvas = document.body.appendChild(document.createElement("canvas"));
    canvas.id = "own";
    canvas.tabIndex = 0;
    canvas.style.cssText = "position: fixed; inset: 0; width: 200px; height: 200px";
    const home = { yaw: -0.5, pitch: 0.25 };
    const viewer = await window.page.createViewer(canvas, {
      camera: home,
      controls: {
        yaw: [-1, 1],
        pitch: [0, 1.25],
        keys: {
          ArrowLeft: (viewer) => viewer.rotate(0.1, 0),
          f: false,
          r: (viewer) => viewer.setCamera(home),
        },
      },
    });
    await viewer.load("quad.glb");
    return viewer;
  });
  const at = async () => side(await viewer.evaluate((v) => v.camera));
  const expectAt = async (yaw: number, pitch: number) => {
    const now = await at();
    expect(now.yaw).toBeCloseTo(yaw);
    expect(now.pitch).toBeCloseTo(pitch);
  };
  const drag = async (dx: number, dy: number) => {
    await page.mouse.move(100, 100);
    await page.mouse.down();
    await page.mouse.move(100 + dx, 100 + dy);
    await page.mouse.up();
  };
  await expectAt(-0.5, 0.25);
  await drag(300, 300);
  await expectAt(-1, 1.25);
  await drag(-400, -300);
  await expectAt(1, 0);

  const canvas = page.locator("#own");
  await canvas.press("f");
  await expectAt(1, 0);
  await canvas.press("R");
  await expectAt(-0.5, 0.25);
  await canvas.press("ArrowLeft");
  await expectAt(-0.4, 0.25);
  await canvas.press("ArrowRight");
  await expectAt(-0.28, 0.25);

  await viewer.evaluate((v) => {
    v.setCamera({ yaw: 2, pitch: 0.25 });
    v.rotate(0.1, 0);
  });
  await expectAt(2, 0.25);
  await viewer.evaluate((v) => v.rotate(-0.1, 0));
  await expectAt(1.9, 0.25);
  await viewer.evaluate((v) => v.dispose());
});

test("the limits can be around the back of the model", async ({ page }) => {
  const cameras = await page.evaluate(async () => {
    const canvas = document.createElement("canvas");
    const viewer = await window.page.createViewer(canvas, {
      camera: { eye: [0, 0, -4], target: [0, 0, 0], fov: 45, near: 0.1, far: 100 },
      controls: { yaw: [Math.PI - 0.5, Math.PI + 0.5], pitch: [0, Number.POSITIVE_INFINITY] },
    });
    const turn = (yaw: number, pitch = 0) => {
      viewer.rotate(yaw, pitch);
      return viewer.camera;
    };
    const cameras = [turn(0.4, -1), turn(0.4), turn(-2, 1)];
    viewer.dispose();
    return cameras;
  });
  const [once, most, least] = cameras.map(side);
  expect(once?.yaw).toBeCloseTo(0.4 - Math.PI);
  expect(once?.pitch).toBeCloseTo(0);
  expect(most?.yaw).toBeCloseTo(0.5 - Math.PI);
  expect(least?.yaw).toBeCloseTo(Math.PI - 0.5);
  expect(least?.pitch).toBeCloseTo(1);
});

/** A viewer with its own controls, 200 pixels wide and high, on top of the page */
const controlled = (page: Page, controls: Controls) =>
  page.evaluateHandle(async (controls) => {
    const canvas = document.body.appendChild(document.createElement("canvas"));
    canvas.id = "own";
    canvas.tabIndex = 0;
    canvas.style.cssText = "position: fixed; inset: 0; width: 200px; height: 200px";
    // The fingers of the test are not known to the browser.
    canvas.setPointerCapture = () => {};
    const viewer = await window.page.createViewer(canvas, {
      camera: { eye: [0, 0, 4], target: [0, 0, 0], fov: 45, near: 0.1, far: 100 },
      controls,
    });
    await viewer.load("quad.glb");
    return viewer;
  }, controls);
/** Moves as many fingers as there are places. */
const fingers = (page: Page, from: [number, number][], to: [number, number][]) =>
  page.evaluate(
    ([from, to]) => {
      const canvas = document.querySelector("#own");
      const tell = (type: string, places: [number, number][]) => {
        for (const [i, [clientX, clientY]] of places.entries()) {
          const at = { clientX, clientY, pointerId: 50 + i, pointerType: "touch", bubbles: true };
          canvas?.dispatchEvent(new PointerEvent(type, at));
        }
      };
      tell("pointerdown", from);
      tell("pointermove", to);
      tell("pointerup", to);
    },
    [from, to] as const,
  );
const dragged = async (page: Page, button: "left" | "right" | "middle", dx: number, dy: number) => {
  await page.mouse.move(100, 100);
  await page.mouse.down({ button });
  await page.mouse.move(100 + dx, 100 + dy);
  await page.mouse.up({ button });
};

test("the mouse, touch, keys and methods keep to the limits of the zoom", async ({ page }) => {
  const viewer = await controlled(page, { zoom: [0.5, 2] });
  const canvas = page.locator("#own");
  const far = () =>
    viewer.evaluate((v) =>
      Math.hypot(...v.camera.eye.map((e, i) => e - (v.camera.target[i] ?? 0))),
    );
  const home = () =>
    viewer.evaluate((v) =>
      v.setCamera({ eye: [0, 0, 4], target: [0, 0, 0], fov: 45, near: 0.1, far: 100 }),
    );
  const press = async (key: string) => {
    for (let i = 0; i < 11; i++) await canvas.press(key);
  };
  const wheel = async (by: number) => {
    await page.mouse.move(100, 100);
    await page.mouse.wheel(0, by);
  };
  const close: [number, number][] = [
    [95, 100],
    [105, 100],
  ];
  const apart: [number, number][] = [
    [10, 100],
    [190, 100],
  ];
  for (const [what, closer, further] of [
    ["wheel", () => wheel(-3000), () => wheel(3000)],
    ["touch", () => fingers(page, close, apart), () => fingers(page, apart, close)],
    ["keys", () => press("+"), () => press("-")],
    [
      "methods",
      () => viewer.evaluate((v) => v.zoom(0.01)),
      () => viewer.evaluate((v) => v.zoom(99)),
    ],
  ] as const) {
    await home();
    await closer();
    await expect.poll(far, `${what}, closer`).toBeCloseTo(2);
    await further();
    await expect.poll(far, `${what}, further`).toBeCloseTo(8);
  }
  await home();
  await viewer.evaluate((v) => v.zoom(1.5));
  expect(await far()).toBeCloseTo(6);

  // Around where the camera was put last
  const fitted = await viewer.evaluate((v) => {
    v.fit();
    return Math.hypot(...v.camera.eye);
  });
  await viewer.evaluate((v) => v.zoom(99));
  expect(await far()).toBeCloseTo(fitted * 2);
  await viewer.evaluate((v) => v.load("quad.glb", { keep: true }));
  await viewer.evaluate((v) => v.zoom(99));
  expect(await far()).toBeCloseTo(fitted * 2);
  await viewer.evaluate((v) => v.load("quad.glb"));
  await viewer.evaluate((v) => v.zoom(99));
  expect(await far()).toBeCloseTo(8);
  await viewer.evaluate((v) => v.dispose());
});

test("nothing moves the camera sideways when the controls say no", async ({ page }) => {
  for (const pan of [true, false]) {
    const viewer = await controlled(page, { pan });
    const canvas = page.locator("#own");
    const menu = () =>
      canvas.evaluate((c) => {
        const event = new MouseEvent("contextmenu", { cancelable: true });
        return c.dispatchEvent(event);
      });
    const moves: [string, () => Promise<unknown>][] = [
      ["right button", () => dragged(page, "right", 40, 20)],
      ["middle button", () => dragged(page, "middle", 40, 20)],
      ["keys", () => canvas.press("Shift+ArrowRight")],
      ["methods", () => viewer.evaluate((v) => v.pan(0.2, 0.1))],
      [
        "touch",
        () =>
          fingers(
            page,
            [
              [60, 100],
              [120, 100],
            ],
            [
              [90, 120],
              [150, 120],
            ],
          ),
      ],
    ];
    for (const [what, move] of moves) {
      const before = await viewer.evaluate((v) => v.camera);
      await move();
      const after = await viewer.evaluate((v) => v.camera);
      if (pan) expect(after.target, what).not.toEqual(before.target);
      else
        for (const [i, v] of after.target.entries())
          expect(v, what).toBeCloseTo(before.target[i] ?? 9);
      expect(side(after).yaw, what).toBeCloseTo(0);
      expect(side(after).pitch, what).toBeCloseTo(0);
    }
    // The menu of the browser
    expect(await menu()).toBe(!pan);
    await dragged(page, "left", 40, 0);
    expect(side(await viewer.evaluate((v) => v.camera)).yaw).toBeCloseTo(-0.32);
    await viewer.evaluate((v) => {
      v.dispose();
      v.canvas.remove();
    });
  }
});

for (const [drag, yaw, pitch] of [
  [0.004, -0.16, 0.08],
  [[0.009, 0.007], -0.36, 0.14],
  [[-0.01, 0], 0.4, 0],
] as const) {
  test(`a drag turns the camera as fast as told: ${drag}`, async ({ page }) => {
    const viewer = await controlled(page, { drag });
    const turned = async () => {
      const now = side(await viewer.evaluate((v) => v.camera));
      expect(now.yaw).toBeCloseTo(yaw);
      expect(now.pitch).toBeCloseTo(pitch);
      await viewer.evaluate((v) =>
        v.setCamera({ eye: [0, 0, 4], target: [0, 0, 0], fov: 45, near: 0.1, far: 100 }),
      );
    };
    await dragged(page, "left", 40, 20);
    await turned();
    await fingers(page, [[100, 100]], [[140, 120]]);
    await turned();
    // The keys and `rotate` have their own steps.
    await page.locator("#own").press("ArrowRight");
    expect(side(await viewer.evaluate((v) => v.camera)).yaw).toBeCloseTo(0.12);
    await viewer.evaluate((v) => v.rotate(0.1, 0));
    expect(side(await viewer.evaluate((v) => v.camera)).yaw).toBeCloseTo(0.22);
    await viewer.evaluate((v) => v.dispose());
  });
}
