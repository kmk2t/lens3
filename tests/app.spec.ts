// The page of packages/app as it is built, with its content policy.
import { readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { expect, type Page, test } from "@playwright/test";

const fixture = (name: string) => join(import.meta.dirname, "../fixtures", name);
const IMAGE = "outside/images/four colors.png";

test.beforeEach(async ({ page }) => {
  page.on("pageerror", (e) => {
    throw e;
  });
  page.on("console", (m) => {
    if (m.type() === "error" && !/draco_bg|ERR_FAILED/.test(m.text())) throw new Error(m.text());
  });
  await page.goto("/");
});

const choose = async (page: Page, input: string, ...names: string[]) => {
  await page.locator(input).setInputFiles(names.map(fixture));
};
const write = (page: Page, name: string, content: string | Buffer) =>
  page
    .locator("#files")
    .setInputFiles([{ name, mimeType: "", buffer: Buffer.from(content as string) }]);
const fact = (page: Page, name: string) =>
  page
    .locator("#facts div")
    .filter({ has: page.getByText(name, { exact: true }) })
    .locator("dd");
const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();

test("opens a chosen file and tells about it", async ({ page }) => {
  await expect(page.getByRole("heading", { name: "Drop a 3D model here" })).toBeVisible();
  await choose(page, "#files", "bones.glb");
  await expect(page).toHaveTitle("bones.glb – lens3");
  await expect(page.getByRole("heading", { name: "Drop a 3D model here" })).toBeHidden();
  await expect(fact(page, "Bones")).toHaveText("2");
  await expect(fact(page, "W × H × D")).toHaveText(/ m$/);
  await expect(page.locator("#player")).toBeHidden();
});

test("the first screen has a sample, and names the formats when asked", async ({ page }) => {
  const formats = page.locator(".kinds p");
  await expect(formats).toBeHidden();
  await expect(page.locator(".kinds summary")).toHaveText(
    /^GLB, glTF, FBX, OBJ, STL and \d+ more formats$/,
  );
  await page.locator(".kinds summary").click();
  await expect(formats).toContainText("VRM");
  const elsewhere: string[] = [];
  page.on("request", (request) => {
    if (new URL(request.url()).origin !== new URL(page.url()).origin) elsewhere.push(request.url());
  });
  await page.locator(".kinds summary").click();
  await write(page, "notes.txt", "no model");
  await expect(page.getByRole("alert")).toContainText("cannot be opened");
  await expect(page.getByRole("alert")).toContainText(
    "These can be opened: GLB, glTF, FBX, OBJ, STL and",
  );
  // The note does not cover what is pressed next.
  const note = await page.getByRole("alert").boundingBox();
  const next = await page.getByRole("button", { name: "Choose files" }).boundingBox();
  expect((note?.y ?? 0) + (note?.height ?? 0)).toBeLessThan(next?.y ?? 0);
  // A sample that comes late does not take the place of what was opened in the meantime.
  let late = () => {};
  await page.route(/sample.*\.glb$/, async (route) => {
    await new Promise<void>((done) => {
      late = done;
    });
    await route.continue();
  });
  await press(page, "Try a sample");
  await choose(page, "#files", "quad.glb");
  await expect(page).toHaveTitle("quad.glb – lens3");
  const got = page.waitForResponse(/sample.*\.glb$/);
  late();
  await (await got).finished();
  await expect(page).toHaveTitle("quad.glb – lens3");
  await page.unroute(/sample.*\.glb$/);
  await page.reload();
  // When it does not come, that is said, and it can be asked for again.
  let fails = true;
  await page.route(/sample.*\.glb$/, (route) => (fails ? route.abort() : route.continue()));
  await press(page, "Try a sample");
  const again = page.getByRole("alert").getByRole("button", { name: "Try again" });
  await expect(again).toBeVisible();
  await expect(page).toHaveTitle("lens3");
  fails = false;
  await again.click();
  await expect(page).toHaveTitle("sample.glb – lens3");
  await expect(fact(page, "Triangles")).toHaveText(/^\d+$/);
  expect(elsewhere).toEqual([]);
});

test("opens a folder that is dropped", async ({ page }) => {
  // Files of a script have no entry, so this is the way of a browser without folders.
  const files = ["outside/outside.gltf", "outside/outside.bin", IMAGE].map((name) => ({
    name: basename(name),
    data: readFileSync(fixture(name)).toString("base64"),
  }));
  const data = await page.evaluateHandle((files) => {
    const data = new DataTransfer();
    for (const { name, data: text } of files) {
      data.items.add(new File([Uint8Array.from(atob(text), (c) => c.charCodeAt(0))], name));
    }
    return data;
  }, files);
  await page.dispatchEvent("body", "drop", { dataTransfer: data });
  await expect(fact(page, "File size")).toHaveText(/, 3 files$/);
  await expect(page.locator("#missing")).toBeEmpty();
  await page.locator("#folder").setInputFiles(fixture("outside"));
  await expect(fact(page, "File size")).toHaveText(/, 3 files$/);
  await expect(page.locator("#textures")).toContainText("64 × 64 PNG");
});

test("says when a file was not where the model has it", async ({ page }) => {
  const elsewhere = page.locator("#elsewhere");
  // Files that are chosen have no folder.
  await choose(page, "#files", "outside/outside.gltf", "outside/outside.bin", IMAGE);
  await expect(elsewhere).toHaveText("Found in another place: four colors.png");
  await page.locator("#folder").setInputFiles(fixture("outside"));
  await expect(page.locator("#textures")).toContainText("64 × 64 PNG");
  await expect(elsewhere).toBeEmpty();
});

test("names the files that are missing, and takes them later", async ({ page }) => {
  await choose(page, "#files", "outside/outside.gltf", "outside/outside.bin");
  await expect(page.locator("#missing")).toContainText("1 file is missing");
  await expect(page.locator("#missing")).toContainText("four colors.png");
  await choose(page, "#more", IMAGE);
  await expect(page.locator("#textures")).toContainText("64 × 64 PNG");
  await expect(page.locator("#missing")).toBeEmpty();
});

test("after a file that cannot be opened, more files still go to the model that is shown", async ({
  page,
}) => {
  await choose(page, "#files", "outside/outside.gltf", "outside/outside.bin");
  await expect(page.locator("#missing")).toContainText("four colors.png");
  await expect(page.locator("#view")).toBeFocused();
  await write(page, "broken.glb", "nothing");
  await expect(page.locator("#error")).not.toBeEmpty();
  await expect(page.locator("#missing")).toContainText("four colors.png");
  await choose(page, "#more", IMAGE);
  await expect(page.locator("#textures")).toContainText("64 × 64 PNG");
  await expect(page.locator("#missing")).toBeEmpty();
});

test("the note about missing files can be closed, and they can still be added", async ({
  page,
}) => {
  const add = page.getByRole("button", { name: "Add missing files" });
  await choose(page, "#files", "outside/outside.gltf", "outside/outside.bin");
  await expect(add).toBeHidden();
  await page.locator("#missing").getByRole("button", { name: "Close" }).click();
  await expect(page.locator("#missing")).toBeEmpty();
  await expect(add).toBeFocused();
  const chooser = page.waitForEvent("filechooser");
  await add.click();
  await (await chooser).setFiles(fixture(IMAGE));
  await expect(page.locator("#textures")).toContainText("64 × 64 PNG");
  await expect(add).toBeHidden();
  await page.goto("/");
  await choose(page, "#files", "outside/outside.gltf");
  await page.locator("#missing").getByRole("button", { name: "Close" }).click();
  await expect(add).toBeFocused();
});

test("waits for the file with the shape", async ({ page }) => {
  await choose(page, "#files", "outside/outside.gltf");
  await expect(page.locator("#missing")).toContainText("outside.bin");
  await expect(page.locator("#missing button").first()).toHaveClass("primary");
  await choose(page, "#files", "outside/outside.bin", IMAGE);
  await expect(fact(page, "Triangles")).toHaveText("2");
  await expect(page.locator("#missing")).toBeEmpty();
});

test("chooses, stops and moves the animation", async ({ page }) => {
  await choose(page, "#files", "moves.glb");
  const slider = page.getByRole("slider", { name: "Time" });
  const time = () => slider.inputValue().then(Number);
  await expect(page.getByRole("button", { name: "Pause" })).toBeVisible();
  await expect.poll(time).toBeGreaterThan(0.1);
  await press(page, "first only");
  await expect(page.locator("#clock")).toHaveText(/ \/ 1\.00 s$/);
  await slider.fill("0.5");
  await expect(page.locator("#clock")).toHaveText("0.50 / 1.00 s");
  await expect(page.getByRole("button", { name: "Play" })).toBeVisible();
  await press(page, "Play");
  await expect.poll(time).not.toBe(0.5);
  await page.locator("#view").press("Space");
  await expect(page.getByRole("button", { name: "Play" })).toBeVisible();
});

test("does not start by itself for people who want less motion", async ({ page }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await choose(page, "#files", "moves.glb");
  await expect(page.getByRole("button", { name: "Play" })).toBeVisible();
  await expect(page.locator("#clock")).toHaveText("0.00 / 2.00 s");
});

test("says why a file cannot be opened, and keeps the model", async ({ page }) => {
  await choose(page, "#files", "quad.glb");
  await expect(fact(page, "Triangles")).toHaveText("2");
  const error = page.getByRole("alert");
  const cases = [
    ["scene.max", "x", /3ds Max as FBX or GLB/],
    ["scene.ma", "//Maya ASCII", /Maya as FBX or GLB/],
    ["scene.c4d", "x", /Cinema 4D as FBX or GLB/],
    ["house.ifc", "ISO-10303-21;FILE_SCHEMA(('IFC4'));", /^IFC files cannot/],
    ["scene.blend", "BLENDER", /File > Export > glTF 2\.0/],
    ["house.skp", "x", /SketchUp as GLB or DAE/],
    ["part.ipt", "x", /never tried with a real file of Inventor/],
    ["notes.txt", "hello", /GLB, glTF, VRM, FBX, USD, USDZ, DAE, OBJ, STL, PLY, 3MF, BVH/],
    ["old.gltf", '{"asset":{"version":"1.0"}}', /Only version 2\.0/],
    ["cut.glb", readFileSync(fixture("quad.glb")).subarray(0, 700), /ends in the middle/],
  ] as const;
  for (const [name, content, reason] of cases) {
    await write(page, name, content as string);
    await expect(error).toHaveText(reason);
    await expect(page).toHaveTitle("quad.glb – lens3");
  }
  await press(page, "Close the error");
  await expect(page.locator("#error")).toBeEmpty();
});

test("tries again when a part could not be loaded", async ({ page }) => {
  await page.context().route(/draco_bg/, (r) => r.abort());
  await choose(page, "#files", "draco.glb");
  await expect(page.getByRole("alert")).toContainText("decoder");
  await page.context().unroute(/draco_bg/);
  await press(page, "Try again");
  await expect(fact(page, "Triangles")).toHaveText("2");
  await expect(page.locator("#error")).toBeEmpty();
});

test("shows that it is loading, and can be stopped", async ({ page }) => {
  await page.context().route(/draco_bg/, () => {});
  await choose(page, "#files", "draco.glb");
  await expect(page.locator("#loading")).toContainText("Loading draco.glb");
  await press(page, "Cancel");
  await expect(page.locator("#loading")).toBeEmpty();
  await choose(page, "#files", "quad.glb");
  await expect(page).toHaveTitle("quad.glb – lens3");
});

test("offers a new start when the GPU does not come back", async ({ page }) => {
  await choose(page, "#files", "quad.glb");
  await expect(page).toHaveTitle("quad.glb – lens3");
  await page.locator("#view").evaluate((canvas) => {
    const context = (canvas as HTMLCanvasElement).getContext("webgl2");
    context?.getExtension("WEBGL_lose_context")?.loseContext();
  });
  await expect(page.getByRole("alert")).toContainText("connection to the GPU was lost");
  await press(page, "Reload");
  await expect(page.getByRole("heading")).toHaveText("Drop a 3D model here");
});

test("opens an OBJ, which has no unit", async ({ page }) => {
  await write(page, "one.obj", "mtllib one.mtl\nv 0 0 0\nv 2 0 0\nv 0 3 0\nf 1 2 3\n");
  await expect(fact(page, "W × H × D")).toHaveText("2 × 3 × 0, no unit");
  await expect(page.locator("#missing")).toContainText("one.mtl");
});

test("opens an FBX with its bones, animation and image", async ({ page }) => {
  await choose(page, "#files", "tube.fbx");
  await expect(fact(page, "W × H × D")).toHaveText("1.00 × 2.00 × 1.00 m");
  await expect(fact(page, "Format")).toHaveText("FBX 7.4");
  await expect(fact(page, "Bones")).toHaveText("2");
  await expect(page.locator("#clock")).toHaveText(/ \/ 1\.00 s$/);
  await expect(page.locator("#missing")).toContainText("tube.png");
  await choose(page, "#more", "tube.png");
  await expect(page.locator("#textures")).toContainText("32 × 32 PNG");
  await expect(page.locator("#missing")).toBeEmpty();
});

test("says what of another format is not shown", async ({ page }) => {
  await write(page, "one.obj", "v 0 0 0\nv 2 0 0\nv 0 3 0\nf 1 2 3\nl 1 2\n");
  await expect(page.locator("#ignored")).toHaveText("Not shown: lines and single points");
  await press(page, "日本語");
  await expect(page.locator("#ignored")).toHaveText("表示していないもの: 線と単独の点");
});

test("counts the splats, and saves them as an image", async ({ page }) => {
  await choose(page, "#files", "splats.spz");
  await expect(fact(page, "Splats")).toHaveText("7");
  await expect(fact(page, "Triangles")).toHaveCount(0);
  await expect(fact(page, "Points")).toHaveCount(0);
  const download = page.waitForEvent("download");
  await press(page, "Save image");
  const file = await (await download).path();
  expect(readFileSync(file).subarray(1, 4).toString()).toBe("PNG");
  await press(page, "日本語");
  await expect(fact(page, "スプラット")).toHaveText("7");
});

test("opens a STEP, and counts the surfaces that cannot be read", async ({ page }) => {
  const step = readFileSync(fixture("bracket.step"), "utf8");
  await write(page, "one.step", step);
  await expect(fact(page, "Format")).toHaveText("STEP");
  await expect(fact(page, "W × H × D")).toHaveText("11.0 × 3.00 × 4.00 cm");
  await expect(page.locator("#ignored")).toBeEmpty();
  await write(page, "one.step", step.replace("CYLINDRICAL_SURFACE", "UNKNOWN_SURFACE"));
  await expect(page.locator("#ignored")).toHaveText(/^Not shown: 1 surface/);
});

test("saves what is on the canvas as a PNG", async ({ page }) => {
  await choose(page, "#files", "quad.glb");
  await expect(page).toHaveTitle("quad.glb – lens3");
  const download = page.waitForEvent("download");
  await press(page, "Save image");
  const file = await download;
  expect(file.suggestedFilename()).toBe("quad.png");
  await expect(page.locator("#saved")).toHaveText(/^Started downloading quad\.png/);
  await page.locator("#saved").getByRole("button", { name: "Close" }).click();
  await expect(page.locator("#saved")).toBeEmpty();
  const bytes = readFileSync(await file.path());
  expect(bytes.subarray(1, 4).toString()).toBe("PNG");
  const width = await page.locator("#view").evaluate((c) => (c as HTMLCanvasElement).width);
  expect(bytes.readUInt32BE(16)).toBe(width);
});

test("metal mirrors the glowing panels of a room", async ({ page }) => {
  await choose(page, "#files", "balls.glb");
  await expect(page).toHaveTitle("balls.glb – lens3");
  await press(page, "Grid");
  const download = page.waitForEvent("download");
  await press(page, "Save image");
  const image = readFileSync(await (await download).path()).toString("base64");
  const ball = await page.evaluate(async (image) => {
    const bytes = Uint8Array.from(atob(image), (c) => c.charCodeAt(0));
    const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
    const { width, height } = bitmap;
    const canvas = new OffscreenCanvas(width, height);
    const context = canvas.getContext("2d") as OffscreenCanvasRenderingContext2D;
    context.drawImage(bitmap, 0, 0);
    const { data } = context.getImageData(0, 0, width, height);
    const green = (x: number, y: number) => data[(y * width + x) * 4 + 1] ?? 0;
    const drawn = (x: number, y: number) => Math.abs(green(x, y) - green(0, 0)) > 8;
    const column = (x: number) =>
      Array.from({ length: height }, (_, y) => y).filter((y) => drawn(x, y));
    const boxOfSmoothBall = () => {
      let left = 0;
      while (left < width && !column(left).length) left++;
      let right = left;
      let [top, bottom] = [height, 0];
      for (let ys = column(right); ys.length; ys = column(++right)) {
        top = Math.min(top, ys[0] ?? top);
        bottom = Math.max(bottom, ys.at(-1) ?? bottom);
      }
      return { left, right, top, bottom };
    };
    const { left, right, top, bottom } = boxOfSmoothBall();
    const at = (u: number, v: number) =>
      green(Math.round(left + u * (right - left)), Math.round(top + v * (bottom - top)));
    const above: number[] = [];
    for (let u = 0.35; u <= 0.65; u += 0.02) {
      for (let v = 0.08; v <= 0.25; v += 0.02) above.push(at(u, v));
    }
    const round = (right - left) / (bottom - top);
    return { round, panel: Math.max(...above), lowerWall: at(0.5, 0.8) };
  }, image);
  // The box is around one ball, not two that touch.
  expect(ball.round).toBeCloseTo(1, 1);
  expect(ball.panel).toBeGreaterThan(240);
  expect(ball.lowerWall).toBeGreaterThan(90);
});

test("switches the language and remembers it", async ({ page }) => {
  await press(page, "日本語");
  await expect(page.getByRole("heading")).toHaveText("3D モデルをここにドロップ");
  await page.reload();
  await expect(page.getByRole("heading")).toHaveText("3D モデルをここにドロップ");
  await choose(page, "#files", "quad.glb");
  await expect(fact(page, "三角形")).toHaveText("2");
  await press(page, "English");
  await expect(fact(page, "Triangles")).toHaveText("2");
});

test("one Tab stop for the tools, and arrows inside", async ({ page }) => {
  await choose(page, "#files", "quad.glb");
  await page.getByRole("button", { name: "Open another" }).focus();
  await page.keyboard.press("ArrowRight");
  await expect(page.getByRole("button", { name: "Grid" })).toBeFocused();
  await page.keyboard.press("Enter");
  await expect(page.getByRole("button", { name: "Grid" })).toHaveAttribute("aria-pressed", "false");
  await page.keyboard.press("End");
  await expect(page.getByRole("button", { name: "日本語" })).toBeFocused();
  await page.keyboard.press("Home");
  await expect(page.getByRole("button", { name: "Fit" })).toBeFocused();
  await page.keyboard.press("ArrowLeft");
  await page.keyboard.press("Enter");
  await expect(page.getByRole("heading", { name: "モデル" })).toBeVisible();
});

test("keeps the model on the screen when one that was opened after it fails", async ({ page }) => {
  await choose(page, "#files", "quad.glb");
  await expect(page).toHaveTitle("quad.glb – lens3");
  await page.evaluate(() => {
    const real = createImageBitmap;
    const gate = new Promise((go) => Object.assign(window, { go }));
    const held = async (...all: Parameters<typeof real>) => {
      await gate;
      return real(...all);
    };
    Object.assign(window, { createImageBitmap: held });
  });
  await choose(page, "#files", "webp.glb");
  await expect(page.locator("#loading")).toContainText("webp.glb");
  await write(page, "bad.glb", "no");
  await expect(page.locator("#error")).not.toBeEmpty();
  await page.evaluate(() => (window as unknown as { go: () => void }).go());
  await expect(page).toHaveTitle("webp.glb – lens3");
  await expect(page.locator("#textures")).toContainText(/ × \d+ webp/i);
  await expect(page.locator("#error")).not.toBeEmpty();
});

test("tells how to turn the model until that was done once", async ({ page }) => {
  const how = page.locator("#how");
  await expect(how).toBeHidden();
  await choose(page, "#files", "quad.glb");
  const said = how.locator("span:visible");
  await expect(said).toHaveText("Drag to turn, right-drag to move, scroll to zoom.");
  await expect(page.locator("#info .how")).toBeHidden();
  await page.locator("#view").focus();
  await page.keyboard.press("Shift");
  await expect(how).toBeVisible();
  await page.locator("#view").click();
  await expect(how).toBeHidden();
  await expect(page.locator("#info .how span:visible")).toHaveText(/^Drag to turn/);
  await expect(page.getByRole("heading", { name: "Controls" })).toBeVisible();
  await page.reload();
  await choose(page, "#files", "quad.glb");
  await expect(page).toHaveTitle("quad.glb – lens3");
  await expect(how).toBeHidden();
});

test.describe("a phone", () => {
  test.use({ viewport: { width: 390, height: 780 }, hasTouch: true });
  test("tells how to turn the model once, without a jump at the first touch", async ({ page }) => {
    await choose(page, "#files", "quad.glb");
    await expect(page.locator("#info .how")).toBeVisible();
    await expect(page.locator("#how")).toBeHidden();
    // The sheet is as high after the first touch as before it.
    const before = await page.locator("#view").boundingBox();
    await page.locator("#view").click();
    expect(await page.locator("#view").boundingBox()).toEqual(before);
    await press(page, "Info");
    await expect(page.locator("#info")).toBeHidden();
  });

  test("has what does not fit in the row behind More", async ({ page }) => {
    await choose(page, "#files", "quad.glb");
    await expect(page).toHaveTitle("quad.glb – lens3");
    const grid = page.getByRole("button", { name: "Grid" });
    await expect(grid).toBeHidden();
    await page.getByRole("button", { name: "More" }).focus();
    await page.keyboard.press("Enter");
    await page.keyboard.press("ArrowDown");
    await expect(page.getByRole("button", { name: "Open another" })).toBeFocused();
    await page.keyboard.press("ArrowUp");
    await expect(page.getByRole("button", { name: "日本語" })).toBeFocused();
    await page.locator("#view").click();
    await expect(grid).toBeHidden();
    await expect(page.getByRole("button", { name: "More" })).toHaveAttribute("tabindex", "0");
    await page.getByRole("button", { name: "More" }).press("Enter");
    await page.keyboard.press("ArrowDown");
    await page.keyboard.press("Escape");
    await expect(page.getByRole("button", { name: "More" })).toBeFocused();
    await press(page, "More");
    await grid.click();
    await expect(grid).toHaveAttribute("aria-pressed", "false");
    await expect(page.getByRole("button", { name: "Background" })).toBeVisible();
    await press(page, "日本語");
    await expect(page.getByRole("button", { name: "その他" })).toBeVisible();
    await expect(page.getByRole("button", { name: "床の線" })).toBeHidden();
    await press(page, "その他");
    const chooser = page.waitForEvent("filechooser");
    await press(page, "別のファイルを開く");
    await chooser;
    await expect(page.getByRole("button", { name: "床の線" })).toBeHidden();
  });
});

for (const width of [1100, 390, 320]) {
  for (const language of ["en-US", "ja-JP"]) {
    test.describe(`${width} ${language}`, () => {
      test.use({ viewport: { width, height: 780 }, locale: language });
      test("nothing is cut off or on top of something else", async ({ page }) => {
        const problems = () =>
          page.evaluate(() => {
            const out: string[] = [];
            const name = (e: Element) => `${e.tagName}#${e.id} ${e.textContent?.slice(0, 20)}`;
            const root = document.documentElement;
            if (root.scrollWidth > root.clientWidth) out.push("the page scrolls sideways");
            for (const e of document.querySelectorAll("button, h1, h2, p, dt, dd, .note")) {
              if (!e.checkVisibility() || e.classList.contains("hidden")) continue;
              if (e.scrollWidth > e.clientWidth + 1 && e.clientWidth) out.push(`cut: ${name(e)}`);
              const box = e.getBoundingClientRect();
              const inside = e.closest(".animations, aside");
              if (!inside && (box.left < 0 || box.right > innerWidth)) out.push(`out: ${name(e)}`);
            }
            const boxes = [...document.querySelectorAll(".tools button, .note, .player, aside")]
              .filter((e) => e.checkVisibility() && e.getBoundingClientRect().height)
              .map((e) => [name(e), e.getBoundingClientRect()] as const);
            for (const [i, [a, x]] of boxes.entries()) {
              for (const [b, y] of boxes.slice(i + 1)) {
                const apart =
                  x.right <= y.left || y.right <= x.left || x.bottom <= y.top || y.bottom <= x.top;
                if (!apart) out.push(`${a} is over ${b}`);
              }
            }
            return out;
          });
        expect(await problems()).toEqual([]);
        await choose(page, "#files", "outside/outside.gltf", "outside/outside.bin");
        await expect(page.locator("#missing")).not.toBeEmpty();
        expect(await problems()).toEqual([]);
        await choose(page, "#files", "moves.glb");
        await expect(page.locator("#player")).toBeVisible();
        expect(await problems()).toEqual([]);
      });
    });
  }
}
