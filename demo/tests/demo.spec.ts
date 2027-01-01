import { globSync, readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import { COUNT, words } from "../src/text.ts";
import { type Area, drag, expect, FIRST, fixture, pixels, shoot, test, wider } from "./page.ts";

const root = join(import.meta.dirname, "../..");
const facts = (page: Page) => page.locator("#facts");
const note = (page: Page) => page.locator("#note");
async function start(page: Page) {
  await page.goto("./");
  await expect(facts(page)).toContainText("dinos.glb", FIRST);
}
const showTools = (page: Page, visible: boolean) =>
  page.evaluate(
    (visibility) => {
      for (const e of document.querySelectorAll<HTMLElement>(".site-bar, .stage > :not(canvas)"))
        e.style.visibility = visibility;
    },
    visible ? "" : "hidden",
  );
/** What the model looks like, without what is on top of it */
async function picture(page: Page) {
  await showTools(page, false);
  const image = await shoot(page.locator(".stage"));
  await showTools(page, true);
  return image;
}

test("the first screen has a model that moves, and that turns and comes closer", async ({
  page,
}) => {
  await start(page);
  const time = page.locator("#time");
  const before = await time.inputValue();
  await expect.poll(() => time.inputValue()).not.toBe(before);
  await page.getByRole("button", { name: "Pause", exact: true }).click();

  const still = await picture(page);
  expect(await picture(page)).toEqual(still);
  await drag(page, page.locator("#room"), 120);
  const turned = await picture(page);
  expect(turned).not.toEqual(still);
  await page.mouse.wheel(0, -300);
  await expect.poll(async () => (await picture(page)).equals(turned)).toBe(false);
});

type Held = { held: { count: number; release(): void } };
function holdImageDecoding(page: Page) {
  return page.addInitScript(() => {
    const decode = window.createImageBitmap.bind(window);
    const { promise, resolve } = Promise.withResolvers<void>();
    const held = { count: 0, release: resolve };
    Object.assign(window, { held });
    window.createImageBitmap = (async (...args: Parameters<typeof decode>) => {
      held.count += 1;
      await promise;
      return decode(...args);
    }) as typeof decode;
  });
}

test("does not show a model before its images are there", async ({ page }) => {
  await holdImageDecoding(page);
  await page.goto("./");
  await page.waitForFunction(() => (window as unknown as Held).held.count > 0, undefined, FIRST);
  await expect(page.locator("#loading")).toBeVisible();
  const early = await picture(page);
  const view = page.locator("#view");
  await view.evaluate((e) => {
    e.style.visibility = "hidden";
  });
  const empty = await picture(page);
  await view.evaluate((e) => {
    e.style.visibility = "";
  });
  expect(early.equals(empty), "nothing of the model is drawn yet").toBe(true);

  await page.evaluate(() => (window as unknown as Held).held.release());
  await expect(facts(page)).toContainText("dinos.glb");
  expect((await picture(page)).equals(empty)).toBe(false);
});

test("opens a file that is chosen", async ({ page }) => {
  await start(page);
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Open your file" }).click();
  await (await chooser).setFiles(fixture("tube.glb"));
  await expect(facts(page)).toContainText("tube.glb");
  await expect(note(page)).toBeHidden();
  await expect(page.locator("#code")).toContainText('viewer.load("tube.glb")');
});

test("opens a file that is dropped", async ({ page }) => {
  await start(page);
  const bytes = readFileSync(fixture("bracket.glb")).toString("base64");
  const data = await page.evaluateHandle((text) => {
    const data = new DataTransfer();
    const bytes = Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
    data.items.add(new File([bytes], "bracket.glb"));
    return data;
  }, bytes);
  await page.dispatchEvent("body", "dragover", { dataTransfer: data });
  await expect(page.locator("#drop")).toHaveCSS("opacity", "1");
  await page.dispatchEvent("body", "drop", { dataTransfer: data });
  await expect(facts(page)).toContainText("bracket.glb");
  await expect(page.locator("#drop")).toHaveCSS("opacity", "0");
});

test("says what is wrong with a file, and keeps the model", async ({ page }) => {
  await start(page);
  const open = (name: string, buffer: Buffer) =>
    page.locator("#files").setInputFiles({ name, mimeType: "", buffer });
  const glb = readFileSync(fixture("tube.glb"));
  const { errors, closed, noModel } = words.en;

  await open("half.glb", glb.subarray(0, glb.length / 2));
  await expect(note(page)).toContainText(`half.glb: ${errors.truncated}`);
  await open("tube.blend", readFileSync(fixture("tube.blend")));
  await expect(note(page)).toContainText(`tube.blend: ${closed.blend}`);
  await open("notes.txt", Buffer.from("no model"));
  await expect(note(page)).toContainText(`notes.txt: ${noModel}`);
  await expect(facts(page)).toContainText("dinos.glb");

  await page.getByRole("button", { name: "日本語" }).click();
  await expect(note(page)).toContainText(`notes.txt: ${words.ja.noModel}`);
  await page.getByRole("button", { name: words.ja.close }).click();
  await expect(note(page)).toBeHidden();
});

test("asks for the other files of a model, and takes them", async ({ page }) => {
  await start(page);
  await page.locator("#files").setInputFiles(fixture("tube.obj"));
  await expect(note(page)).toContainText("tube.mtl");
  const chooser = page.waitForEvent("filechooser");
  await page.getByRole("button", { name: "Add files" }).click();
  await (await chooser).setFiles([fixture("tube.mtl"), fixture("tube.png")]);
  await expect(note(page)).toBeHidden();
  await expect(facts(page)).toContainText("tube.obj");
});

test("has every sentence in both languages", async ({ page }) => {
  await start(page);
  const empty = () =>
    page.evaluate(() =>
      [...document.querySelectorAll<HTMLElement>("[data-ja], [data-ja-label], [data-ja-content]")]
        .filter((e) =>
          [
            "ja" in e.dataset && e.textContent,
            "jaLabel" in e.dataset && e.ariaLabel,
            "jaContent" in e.dataset && e.getAttribute("content"),
          ].some((text) => text === "" || text === null),
        )
        .map((e) => e.outerHTML),
    );
  expect(await empty()).toEqual([]);
  const english = await page.locator("main").innerText();

  await page.getByRole("button", { name: "日本語" }).click();
  await expect(page.locator("html")).toHaveAttribute("lang", "ja");
  await expect(page.locator("h1")).toHaveText(words.ja.heading);
  expect(await empty()).toEqual([]);
  // What is the same in both: names, numbers and code
  const code = await page.locator("#code").innerText();
  const lines = (text: string) => new Set(text.replace(code, "").split("\n").filter(Boolean));
  const names = new Set<string>(["npm install miru3d", "1.0", "dinos.glb"]);
  const before = lines(english);
  const same = [...lines(await page.locator("main").innerText())].filter((l) => before.has(l));
  expect(same.filter((line) => !names.has(line))).toEqual([]);

  await page.reload();
  await expect(page.locator("h1")).toHaveText(words.ja.heading);
});

test.describe("in Japanese", () => {
  test.use({ locale: "ja-JP" });
  test("starts in the language of the browser", async ({ page }) => {
    await start(page);
    await expect(page.locator("h1")).toHaveText(words.ja.heading);
    await expect(page).toHaveTitle(words.ja.title);
  });
});

test("the switches change the picture and the code", async ({ page }) => {
  await start(page);
  await page.getByRole("button", { name: "Pause", exact: true }).click();
  const code = page.locator("#code");
  let last = await picture(page);
  const changed = async () => {
    await expect.poll(async () => (await picture(page)).equals(last)).toBe(false);
    last = await picture(page);
  };
  await expect(page.getByRole("radio", { name: "Studio" })).toBeChecked();
  await expect(code).toContainText("0x3a3d42");
  await page.getByText("Evening", { exact: true }).click();
  await expect(code).toContainText("0xffab66");
  await changed();
  await page.getByText("Default", { exact: true }).click();
  await expect(code).not.toContainText("environment");
  await changed();
  await page.getByRole("switch", { name: "Shadows" }).click();
  await expect(code).not.toContainText("shadows");
  await changed();
  await page.getByRole("slider", { name: "Exposure" }).fill("1.5");
  await expect(code).toContainText("exposure: 1.5");
  await changed();
  await page.getByRole("switch", { name: "Tone mapping" }).click();
  await changed();
  // Nothing is left but the three lines of the heading.
  expect((await code.innerText()).split("\n").filter(Boolean)).toEqual([
    'import { createViewer } from "miru3d";',
    'const viewer = await createViewer(document.querySelector("canvas"));',
    'await viewer.load("dinos.glb");',
  ]);
});

test("opens the other samples", async ({ page }) => {
  await start(page);
  for (const [button, file] of [
    ["House", "house.vox"],
    ["Knot", "knot.spz"],
    ["Orrery", "orrery.glb"],
  ] as const) {
    await page.getByRole("button", { name: button }).click();
    await expect(facts(page)).toContainText(file);
    await expect(note(page)).toBeHidden();
  }
  await page.getByRole("button", { name: "Clear coat" }).click();
  await expect(page.getByRole("button", { name: "Clear coat" })).toHaveAttribute(
    "aria-pressed",
    "true",
  );
});

for (const [width, height] of [
  [320, 568],
  [390, 844],
  [844, 390],
  [667, 331],
  [768, 1024],
  [1280, 800],
  [1920, 1080],
] as const)
  test(`fits ${width}x${height}, and nothing covers the dinosaurs`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await start(page);
    expect(await wider(page)).toBeLessThanOrEqual(0);
    expect(
      await page.evaluate(() => document.documentElement.scrollHeight - innerHeight),
      "nothing to scroll",
    ).toBeLessThanOrEqual(0);
    await expect(page.getByRole("button", { name: "Open your file" })).toBeInViewport({ ratio: 1 });
    for (const button of await page.locator("#fit, [data-sample], [data-do=open]").all())
      await button.click({ trial: true });

    await page.getByRole("button", { name: "Pause", exact: true }).click();
    const tools: Area[] = await page.evaluate(() =>
      [
        ...document.querySelectorAll(
          "h1, .install, #facts, .panel, .tools > *, .dock, .tabs, .site-bar",
        ),
      ]
        .map((e) => e.getBoundingClientRect().toJSON())
        .filter(({ width, height }) => width > 0 && height > 0),
    );
    expect(tools.length).toBeGreaterThan(5);
    const time = page.locator("#time");
    const all = Number(await time.getAttribute("max"));
    for (const share of [0, 0.3, 0.6, 0.9]) {
      await time.fill(`${all * share}`);
      const covered = await pixels(page, await picture(page), tools);
      expect(
        covered.map(({ colorful }) => colorful),
        `at ${share} of the animation`,
      ).toEqual(tools.map(() => 0));
    }
  });

test("a window with very little room scrolls to all of the buttons", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 170 });
  await start(page);
  expect(await wider(page)).toBeLessThanOrEqual(0);
  for (const button of await page.locator("#fit, [data-sample], [data-do=open]").all())
    await button.click({ trial: true });
});

test("what is chosen before the viewer is ready opens first", async ({ page }) => {
  let go = () => {};
  const asked = new Promise<void>((resolve) => {
    go = resolve;
  });
  await page.route("**/miru3d_web_bg-*.wasm", async (route) => {
    await asked;
    await route.continue();
  });
  await page.goto("./");
  await page.getByRole("button", { name: "House" }).click();
  go();
  await expect(facts(page)).toContainText("house.vox", FIRST);
});

const codeSticksOut = (page: Page) =>
  page.locator("#codes pre").evaluate((pre) => {
    const box = pre.parentElement?.getBoundingClientRect();
    return Math.max(0, Math.round(pre.getBoundingClientRect().right - (box?.right ?? 0)));
  });

test("the sheets of a phone have the look and the code", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await start(page);
  const evening = page.getByText("Evening", { exact: true });
  await expect(evening).toBeHidden();
  await page.getByRole("button", { name: "Look", exact: true }).click();
  await evening.click();
  await expect(page.locator("#code")).toContainText("0xffab66");
  await page.keyboard.press("Escape");
  await expect(evening).toBeHidden();
  const button = page.getByRole("button", { name: "Code", exact: true });
  await expect(button).toBeVisible();
  await button.click();
  await expect(page.locator("#code")).toBeInViewport();
  expect(await codeSticksOut(page)).toBe(0);
  await page.locator("#codes").getByRole("button", { name: "Close" }).click();
  await expect(page.locator("#code")).toBeHidden();
});

test("the code is folded until it is asked for", async ({ page }) => {
  await start(page);
  const button = page.getByRole("button", { name: "The code for this" });
  await expect(page.locator("#code")).toBeHidden();
  await button.click();
  await expect(button).toHaveAttribute("aria-expanded", "true");
  await expect(page.locator("#code")).toBeVisible();
  expect(await codeSticksOut(page)).toBe(0);
  await button.click();
  await expect(page.locator("#code")).toBeHidden();
});

test("the docs name the formats of the README, and the site runs the package from npm", () => {
  const table = readFileSync(join(root, "README.md"), "utf8")
    .split("## What it opens")[1]
    ?.split("\n\n")[1];
  const named = (table ?? "")
    .split("\n")
    .slice(2)
    .map((row) => row.split("|")[1]?.trim() ?? "")
    // Only the Mac app opens BLEND.
    .filter((name) => name !== "BLEND")
    .flatMap((name) => (name === "Gaussian splat" ? ["SPLAT", "SPZ"] : name.split(/, | /)))
    .filter((name) => name !== "(MMD)")
    .sort();
  expect(named).toHaveLength(COUNT);
  const installed = createRequire(import.meta.url);
  for (const file of ["docs/formats.md", "docs/ja/formats.md"]) {
    const rows = [
      ...readFileSync(join(import.meta.dirname, "..", file), "utf8").matchAll(
        /^\| (\w+) +\| .*\| ([^|]+?) *\|$/gm,
      ),
    ].filter(([, name]) => name !== "Format");
    expect(rows.map(([, name]) => name).sort(), file).toEqual(named);
    for (const [, name, from = ""] of rows)
      if (from.startsWith("`"))
        expect(() => installed.resolve(from.slice(1, -1)), name).not.toThrow();
  }

  const code = globSync("{src,site,examples}/**/*.ts", { cwd: join(import.meta.dirname, "..") });
  expect(code.length).toBeGreaterThan(10);
  for (const name of code)
    expect(readFileSync(join(import.meta.dirname, "..", name), "utf8")).not.toMatch(
      /from ".*(packages|crates)\//,
    );
  const lock = readFileSync(join(import.meta.dirname, "../bun.lock"), "utf8");
  expect(lock).toMatch(/"miru3d": \["miru3d@\d+\.\d+\.\d+", "", /);
});
