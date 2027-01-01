// What the tests of all pages share
import { join } from "node:path";
import { test as base, expect, type Locator, type Page } from "@playwright/test";

export { expect };

const root = join(import.meta.dirname, "../..");
export const fixture = (name: string) => join(root, "fixtures", name);

/**
 * How long the first model of a page may take. The first page of a browser also compiles the
 * WebAssembly and the shaders, which took more than the usual 5 seconds on a machine that had just
 * started.
 */
export const FIRST = { timeout: 30_000 };

/** While Playwright takes a picture in WebKit, it adds a style, which the policy of the page refuses. */
let shooting = false;

// No page may report an error, or ask another server for anything.
export const test = base.extend<{ page: Page }>({
  page: async ({ page, baseURL }, use) => {
    const problems: string[] = [];
    page.on("pageerror", (error) => problems.push(error.message));
    page.on("console", (m) => {
      const own = shooting && m.text().startsWith("Refused to apply a stylesheet");
      if (m.type() === "error" && !own) problems.push(m.text());
    });
    page.on("request", (request) => {
      const url = request.url();
      if (!/^(blob|data):/.test(url) && !url.startsWith(baseURL ?? "")) problems.push(url);
    });
    await use(page);
    expect(problems).toEqual([]);
  },
});

export async function shoot(of: Locator) {
  shooting = true;
  const image = await of.screenshot();
  shooting = false;
  return image;
}

export interface Area {
  x: number;
  y: number;
  width: number;
  height: number;
}
/**
 * How many pixels of a picture are colorful, and how many nearly black. What is behind a model is
 * neither. With areas, it counts inside of each of them.
 */
export async function pixels(page: Page, image: Buffer, areas?: readonly Area[]) {
  const found = await page.evaluate(
    async ([data, areas]) => {
      const bytes = Uint8Array.from(atob(data), (c) => c.charCodeAt(0));
      const bitmap = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
      const context = new OffscreenCanvas(bitmap.width, bitmap.height).getContext("2d");
      if (!context) throw new Error("no 2D canvas");
      context.drawImage(bitmap, 0, 0);
      const all = { x: 0, y: 0, width: bitmap.width, height: bitmap.height };
      return (areas ?? [all]).map(({ x, y, width, height }) => {
        const { data } = context.getImageData(x, y, Math.max(1, width), Math.max(1, height));
        let [colorful, black] = [0, 0];
        for (let i = 0; i < data.length; i += 4) {
          const rgb = [...data.subarray(i, i + 3)];
          const [low, high] = [Math.min(...rgb), Math.max(...rgb)];
          if (high - low > 70) colorful += 1;
          if (high < 100) black += 1;
        }
        return { colorful, black };
      });
    },
    [image.toString("base64"), areas] as const,
  );
  return found;
}

/** Turns the model by a drag over the middle of an element. */
export async function drag(page: Page, over: Locator, by: number) {
  const box = await over.boundingBox();
  if (!box) throw new Error("nothing to drag over");
  const [x, y] = [box.x + box.width / 2, box.y + box.height / 2];
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + by, y, { steps: 4 });
  await page.mouse.up();
}

export const wider = (page: Page) =>
  page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
