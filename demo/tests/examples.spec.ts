import { readFileSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { EXAMPLES, FROM } from "../examples/list.ts";
import { drag, expect, FIRST, fixture, pixels, shoot, test } from "./page.ts";

const view = (page: Page) => page.locator(".view");
const picture = (page: Page) => shoot(view(page));
const colorful = async (page: Page) => (await pixels(page, await picture(page)))[0]?.colorful ?? 0;
const visited = new Set<string>();

async function open(page: Page, name: string) {
  visited.add(name);
  await page.goto(`./examples/${name}/`);
  await expect.poll(() => colorful(page), FIRST).toBeGreaterThan(500);
  const code = readFileSync(join(import.meta.dirname, "../examples", name, "main.ts"), "utf8");
  expect(await page.locator(".source code").textContent(), "shows its own code").toBe(
    code.trimEnd(),
  );
}
async function changes(page: Page, act: () => Promise<unknown>) {
  const before = await picture(page);
  await act();
  await expect.poll(async () => (await picture(page)).equals(before)).toBe(false);
}
/** Presses a key for the canvas, and leaves it again, as the mark of the focus is in the picture. */
async function press(page: Page, key: string) {
  const canvas = view(page).locator("canvas");
  await canvas.press(key);
  await canvas.blur();
}
async function settles(page: Page) {
  let last = await picture(page);
  await expect
    .poll(async () => {
      const before = last;
      last = await picture(page);
      return last.equals(before);
    })
    .toBe(true);
  return last;
}

test("hello: turns", async ({ page }) => {
  await open(page, "hello");
  // The dinosaurs move all the time, but only from behind they have no eyes and no mouths.
  const black = async () => (await pixels(page, await picture(page)))[0]?.black ?? 0;
  const faces = await black();
  expect(faces).toBeGreaterThan(100);
  await expect
    .poll(async () => {
      await drag(page, view(page), 90);
      return black();
    })
    .toBeLessThan(faces / 4);
});

test("light-and-shadows: moves and colors the sun", async ({ page }) => {
  await open(page, "light-and-shadows");
  await changes(page, () => page.getByRole("slider", { name: "Sun: around" }).fill("-90"));
  await changes(page, () => page.getByLabel("Sun: color").fill("#3060ff"));
  await changes(page, () => page.getByRole("slider", { name: "Shadow: blur" }).fill("0.1"));
  await changes(page, () => page.getByRole("slider", { name: "Shadow: strength" }).fill("0"));
});

test("environment: changes the room, and takes an image", async ({ page }) => {
  await open(page, "environment");
  await changes(page, () => page.getByRole("switch", { name: "Above" }).click());
  await changes(page, () => page.getByLabel("Walls").fill("#203040"));
  await changes(page, () => page.getByText("Glass", { exact: true }).click());

  // A sky that is red, as an image of 8 x 4
  const image = Buffer.concat([
    Buffer.from("#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y 4 +X 8\n"),
    Buffer.from(Array.from({ length: 32 }, () => [200, 10, 10, 129]).flat()),
  ]);
  const input = page.locator("input[type=file]");
  await changes(page, () => input.setInputFiles({ name: "red.hdr", mimeType: "", buffer: image }));
  const unreadable = page.getByRole("alert");
  await expect(unreadable).toBeHidden();
  await input.setInputFiles({ name: "no.hdr", mimeType: "", buffer: Buffer.from("no image") });
  await expect(unreadable).toBeVisible();
  // The panels are back, and so are their switches.
  await changes(page, () => page.getByRole("switch", { name: "Above" }).click());
  await changes(page, () => page.getByRole("button", { name: "Start over" }).click());
  await expect(unreadable).toBeHidden();
});

test("camera: flies to a place", async ({ page }) => {
  await open(page, "camera");
  const whole = await settles(page);
  const button = page.getByRole("button", { name: "The sun" });
  await changes(page, () => button.click());
  await expect(button).toHaveAttribute("aria-pressed", "true");
  const sun = await settles(page);
  await page.getByRole("button", { name: "The gears" }).click();
  await expect.poll(async () => (await picture(page)).equals(sun)).toBe(false);
  await page.getByRole("button", { name: "All of it" }).click();
  await expect.poll(async () => (await picture(page)).equals(whole)).toBe(true);
});

test("animation: plays, pauses, steps and chooses", async ({ page }) => {
  await open(page, "animation");
  const play = page.getByRole("button", { name: "Play" });
  const now = page.locator("#now");
  await expect(play).toHaveAttribute("aria-pressed", "true");
  const before = await now.textContent();
  await expect(now).not.toHaveText(before ?? "");
  await play.click();
  await expect(play).toHaveAttribute("aria-pressed", "false");
  await settles(page);

  await changes(page, () => page.getByRole("slider", { name: "Time" }).fill("0.5"));
  await expect(now).toHaveText("0.50");
  await changes(page, () => page.getByRole("button", { name: "One step forward" }).click());
  await expect(now).toHaveText("0.53");
  await page.getByRole("button", { name: "One step back" }).click();
  await expect(now).toHaveText("0.50");

  await page.getByRole("combobox", { name: "Animation" }).selectOption("first only");
  await expect(play).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByRole("slider", { name: "Time" })).toHaveAttribute("max", "1");
});

test("limits: stops at the limit, and takes other limits", async ({ page }) => {
  await open(page, "limits");
  const first = await settles(page);
  const turn = async () => {
    for (let i = 0; i < 3; i += 1) await drag(page, view(page), 200);
    await page.mouse.move(0, 0);
  };
  await changes(page, turn);
  const stopped = await settles(page);
  await turn();
  expect((await settles(page)).equals(stopped), "it does not turn any further").toBe(true);

  await press(page, "r");
  await expect.poll(async () => (await picture(page)).equals(first)).toBe(true);
  await changes(page, () => press(page, "ArrowLeft"));
  await press(page, "r");

  await page.getByRole("switch", { name: "Arrow keys turn it" }).click();
  await page.getByRole("slider", { name: "Turns this far" }).fill("180");
  await expect.poll(() => colorful(page)).toBeGreaterThan(500);
  await changes(page, turn);
  const further = await settles(page);
  expect(further.equals(stopped), "it turns further than before").toBe(false);
  await press(page, "ArrowLeft");
  expect((await settles(page)).equals(further), "the key does nothing now").toBe(true);
});

test("open-files: names the missing files, and takes them", async ({ page }) => {
  await open(page, "open-files");
  const [name, missing] = [page.locator("#name"), page.locator("#missing")];
  await expect(name).toHaveText("house.vox");
  await expect(missing).toBeHidden();

  await page.getByRole("button", { name: "Try one without its files" }).click();
  await expect(missing).toContainText("outside.bin");
  await changes(page, () => page.getByRole("button", { name: "Add them" }).click());
  await expect(missing).toBeHidden();
  await expect(name).toHaveText("outside.gltf");

  await page.locator("#files").setInputFiles(fixture("tube.obj"));
  await expect(name).toHaveText("tube.obj");
  await expect(missing).toContainText("tube.mtl");
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Add them" }).click();
  await (await chooser).setFiles([fixture("tube.mtl"), fixture("tube.png")]);
  await expect(missing).toBeHidden();

  const bytes = readFileSync(fixture("bracket.glb")).toString("base64");
  const data = await page.evaluateHandle((text) => {
    const data = new DataTransfer();
    const bytes = Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
    data.items.add(new File([bytes], "bracket.glb"));
    return data;
  }, bytes);
  await page.dispatchEvent("body", "drop", { dataTransfer: data });
  await expect(name).toHaveText("bracket.glb");

  const broken = { name: "half.glb", mimeType: "", buffer: readFileSync(fixture("tube.glb")) };
  broken.buffer = broken.buffer.subarray(0, broken.buffer.length / 2);
  await page.locator("#files").setInputFiles(broken);
  await expect(page.getByRole("alert")).toContainText("truncated");
});

test("formats: opens every one of them", async ({ page }) => {
  await open(page, "formats");
  const files = await page
    .getByRole("radio")
    .evaluateAll((radios) => radios.map((radio) => (radio as HTMLInputElement).value));
  expect(files).toHaveLength(20);
  for (const file of files) {
    await page.locator(`label:has([value="${file}"])`).click();
    await expect(page.locator("#file")).toHaveText(file);
    await expect(page.locator("#format")).not.toHaveText("–");
    const shape = (await page.locator("#shape").textContent())?.split(" / ").map(Number) ?? [];
    expect(Math.max(...shape), file).toBeGreaterThan(0);
  }
  await expect(page.locator("#importer")).toHaveText("miru3d/importers/mmd");
  await changes(page, () => page.locator('label:has([value="tube.glb"])').click());
});

test("splats: draws and turns", async ({ page }) => {
  await open(page, "splats");
  const count = Number((await page.locator("#count").textContent())?.replaceAll(",", ""));
  expect(count).toBeGreaterThan(1000);
  await settles(page);
  await changes(page, () => drag(page, view(page), 80));
});

test("edit: changes a part, takes it back, and saves a GLB that opens again", async ({ page }) => {
  await open(page, "edit");
  const part = page.getByRole("combobox", { name: "Part" });
  const undo = page.getByRole("button", { name: "Undo" });
  await expect(undo).toBeDisabled();
  await view(page).locator("canvas").click();
  await expect(part).not.toHaveValue("");

  await part.selectOption("Seat");
  const plain = await settles(page);
  await changes(page, () => page.getByRole("button", { name: "Red", exact: true }).click());
  await undo.click();
  await expect.poll(async () => (await picture(page)).equals(plain)).toBe(true);
  await page.getByRole("button", { name: "Redo" }).click();
  await changes(page, () => page.getByRole("button", { name: "Up", exact: true }).click());
  await changes(page, () => page.getByRole("button", { name: "Delete" }).click());
  await expect(part.getByRole("option", { name: "Seat" })).toHaveCount(0);

  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: "Save as GLB" }).click();
  const saved = await download;
  expect(saved.suggestedFilename()).toBe("chair-edited.glb");
  const file = { name: "chair-edited.glb", mimeType: "", buffer: readFileSync(await saved.path()) };
  await page.goto("./examples/open-files/");
  await expect(page.locator("#name")).toHaveText("house.vox");
  await page.locator("#files").setInputFiles(file);
  await expect(page.locator("#name")).toHaveText("chair-edited.glb");
});

test("every example has a test", () => {
  const tested = readFileSync(import.meta.filename, "utf8").matchAll(/^test\("([\w-]+): /gm);
  expect([...tested].map(([, name]) => name)).toEqual(EXAMPLES.map(({ name }) => name));
});

test("the list takes choices that follow each other at once", async ({ page }) => {
  await page.goto("./examples/");
  await page.locator("#filters input").evaluateAll((all) => {
    for (const radio of all.slice(1)) (radio as HTMLInputElement).click();
  });
  const last = EXAMPLES.filter((example) => example.from === FROM.at(-1)).length;
  await expect(page.locator("#cards > li").filter({ visible: true })).toHaveCount(last);
});

test("the list shows the examples of one entry, with the keyboard too", async ({ page }) => {
  await page.goto("./examples/");
  const cards = page.locator("#cards > li");
  await expect(cards).toHaveCount(EXAMPLES.length);
  await expect(page.getByRole("radio", { name: "All 10" })).toBeChecked();
  await page.getByRole("radio", { name: "All 10" }).focus();
  for (const from of FROM) {
    await page.keyboard.press("ArrowRight");
    const count = EXAMPLES.filter((example) => example.from === from).length;
    await expect(
      page
        .getByRole("radio", { name: `${from}${count}`.replace(/\d+$/, "") })
        .and(page.locator(":checked")),
    ).toHaveCount(1);
    await expect(cards.filter({ visible: true })).toHaveCount(count);
    await expect(page.locator(`label:has(:checked) .count`)).toHaveText(`${count}`);
  }
  await page.getByRole("link", { name: "Change parts and save" }).first().click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Change parts and save");
  await page.waitForLoadState("networkidle");
  await page.goBack();
  await expect(cards.filter({ visible: true })).toHaveCount(1);
});
