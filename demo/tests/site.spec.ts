// What every page of the site has: the bar, the menu, the theme and the language
import type { Page } from "@playwright/test";
import { expect, FIRST, test, wider } from "./page.ts";

/** For a page that the test leaves: Safari reports what it still loads, such as its model. */
const LOADED = { waitUntil: "networkidle" } as const;

const menuButton = (page: Page) => page.getByRole("button", { name: "Menu", exact: true });
const menu = (page: Page) => page.locator("#site-menu");
const themeButton = (page: Page) => page.locator("#site-theme");
const html = (page: Page) => page.locator("html");
const scheme = (page: Page) =>
  page.evaluate(() => {
    const probe = document.createElement("i");
    probe.style.setProperty("color", "light-dark(rgb(1, 1, 1), rgb(2, 2, 2))");
    document.body.append(probe);
    const dark = getComputedStyle(probe).color === "rgb(2, 2, 2)";
    probe.remove();
    return dark ? "dark" : "light";
  });

for (const [part, language] of [
  ["docs/", "en"],
  ["docs/", "ja"],
  ["docs/reference/", "en"],
  ["examples/", "en"],
] as const)
  test(`all pages of ${part} in ${language} work on a phone and on a computer`, async ({
    page,
    baseURL,
  }) => {
    await page.goto("./examples/");
    if (language === "ja") await page.locator("#site-language").click();
    const links = await menu(page)
      .locator("a")
      .evaluateAll((all) => all.map((a) => (a as HTMLAnchorElement).href));
    const inReference = part === "docs/reference/";
    const pages = links.filter(
      (url) =>
        url.startsWith(`${baseURL}${part}`) &&
        url.includes("/docs/reference/") === inReference &&
        !url.endsWith(".txt"),
    );
    expect(pages).toHaveLength({ "docs/": 9, "docs/reference/": 4, "examples/": 11 }[part]);
    for (const url of pages) {
      await page.setViewportSize({ width: 390, height: 844 });
      await page.goto(url, LOADED);
      await expect(page.locator("h1")).toHaveCount(1);
      await expect(html(page)).toHaveAttribute("lang", language);
      expect(await wider(page), `${url} on a phone`).toBeLessThanOrEqual(0);
      await expect(menu(page).locator('[aria-current="page"]')).toHaveCount(1);
      await page.setViewportSize({ width: 1280, height: 800 });
      expect(await wider(page), `${url} on a computer`).toBeLessThanOrEqual(0);
    }
  });

test("code has one size on all pages, which a phone does not change", async ({
  page,
  browserName,
}) => {
  await page.setViewportSize({ width: 390, height: 844 });
  for (const path of ["./", "./docs/", "./examples/hello/"]) {
    await page.goto(path, LOADED);
    const sizes = await page
      .locator("pre code")
      .evaluateAll((all) => [...new Set(all.map((code) => getComputedStyle(code).fontSize))]);
    expect(sizes, path).toEqual(["14px"]);
    // Safari only knows it on a phone.
    if (browserName === "chromium") await expect(html(page)).toHaveCSS("text-size-adjust", "100%");
  }
});

test("the model of an example does not cover its code", async ({ page }) => {
  await page.setViewportSize({ width: 1280, height: 800 });
  for (const name of ["hello", "formats"]) {
    await page.goto(`./examples/${name}/`, LOADED);
    await page.locator(".steps").scrollIntoViewIfNeeded();
    const gap = await page.evaluate(() => {
      const box = (of: string) => document.querySelector(of)?.getBoundingClientRect();
      return (box(".source")?.top ?? 0) - (box(".view")?.bottom ?? 0);
    });
    expect(gap, name).toBeGreaterThan(0);
  }
});

test("the way back shows what was chosen on another page", async ({ page }) => {
  await page.goto("./examples/");
  await menuButton(page).click();
  await expect(menu(page)).toBeVisible();
  // Playwright turns off the cache that browsers keep for the way back, so this only says it.
  await page.evaluate(() => {
    localStorage.setItem("miru3d-language", "ja");
    localStorage.setItem("miru3d-theme", "dark");
    dispatchEvent(new PageTransitionEvent("pageshow", { persisted: true }));
  });
  await expect(menu(page)).toBeHidden();
  await expect(html(page)).toHaveAttribute("lang", "ja");
  await expect(page.locator("#site-language")).toHaveAttribute("lang", "en");
  expect(await scheme(page)).toBe("dark");
});

test("the bar and the menu work with the keyboard alone", async ({ page, browserName }) => {
  await page.goto("./docs/");
  // Safari only stops at links with the Option key.
  const tab = browserName === "webkit" ? "Alt+Tab" : "Tab";
  const focused = async () => {
    const snapshot = await page.locator(":focus").ariaSnapshot();
    return /"(.+)"/.exec(snapshot)?.[1];
  };
  const stops = [];
  for (let i = 0; i < 8; i += 1) {
    await page.keyboard.press(tab);
    stops.push(await focused());
  }
  expect(stops).toEqual([
    "Skip to the content",
    "miru3d",
    "Docs",
    "Examples",
    "GitHub",
    "日本語",
    "Use the dark theme",
    "Menu",
  ]);

  await page.keyboard.press("Enter");
  await expect(menu(page)).toBeVisible();
  await page.keyboard.press(tab);
  expect(await focused()).toBe("Close the menu");
  await page.keyboard.press("Escape");
  await expect(menu(page)).toBeHidden();
  await expect(menuButton(page)).toBeFocused();

  await page.keyboard.press("Enter");
  await menu(page).getByRole("link", { name: "Light and shadows" }).first().focus();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/docs\/light-and-shadows\.html$/);
  await themeButton(page).focus();
  await page.keyboard.press("Enter");
  expect(await scheme(page)).toBe("dark");
  await page.locator("#site-language").focus();
  await page.keyboard.press("Enter");
  await expect(page).toHaveURL(/docs\/ja\/light-and-shadows\.html$/);
});

test("the theme is the one of the device, until another is chosen for all pages", async ({
  page,
}) => {
  await page.emulateMedia({ colorScheme: "dark" });
  await page.goto("./docs/");
  expect(await scheme(page)).toBe("dark");
  await page.emulateMedia({ colorScheme: "light" });
  expect(await scheme(page)).toBe("light");

  await page.getByRole("button", { name: "Use the dark theme" }).click();
  expect(await scheme(page)).toBe("dark");
  await page.reload();
  expect(await scheme(page)).toBe("dark");
  await page.goto("./examples/");
  expect(await scheme(page)).toBe("dark");
  await page.goto("./");
  expect(await scheme(page)).toBe("dark");
  await page.getByRole("button", { name: "Use the light theme" }).click();
  await page.emulateMedia({ colorScheme: "dark" });
  expect(await scheme(page), "the page follows the device again").toBe("dark");
});

test("the language stays from page to page", async ({ page }) => {
  await page.goto("./docs/open-files.html");
  await page.getByRole("link", { name: "日本語" }).click();
  await expect(page).toHaveURL(/docs\/ja\/open-files\.html$/);
  await expect(page.locator("h1")).toHaveText("ファイルを開く");

  await page.locator(".site-bar").getByRole("link", { name: "Examples" }).click();
  await expect(html(page)).toHaveAttribute("lang", "ja");
  await page.getByRole("link", { name: "寄るカメラ" }).first().click();
  await expect(page.locator("h1")).toHaveText("寄るカメラ");
  await expect(page).toHaveTitle(/寄るカメラ/);
  await page.getByRole("link", { name: "Docs: カメラと操作" }).click();
  await expect(page).toHaveURL(/docs\/ja\/camera-and-controls\.html$/);
  await page.getByRole("link", { name: "動かしてみる: 寄るカメラ" }).click();
  await expect(page).toHaveURL(/examples\/camera\/$/);
  await page.locator(".site-name").click();
  await expect(html(page)).toHaveAttribute("lang", "ja");
  await page.getByRole("button", { name: "English" }).click();
  await expect(html(page)).toHaveAttribute("lang", "en");
  await expect(page.locator("#facts")).toContainText("triangles", FIRST);
});

test("the reference says in Japanese that it is in English", async ({ page }) => {
  await page.goto("./docs/reference/miru3d.html");
  const note = page.getByText("API の一覧は英語だけです。");
  await expect(note).toBeHidden();
  await page.getByRole("button", { name: "日本語" }).click();
  await expect(note).toBeVisible();
});

test("the code is copied", async ({ page, context, browserName }) => {
  test.skip(browserName === "webkit", "WebKit does not let a test read the clipboard");
  await context.grantPermissions(["clipboard-read", "clipboard-write"]);
  await page.goto("./docs/");
  await page.getByRole("button", { name: "Copy", exact: true }).first().click();
  await expect(page.getByRole("button", { name: "Copied" })).toBeVisible();
  expect(await page.evaluate(() => navigator.clipboard.readText())).toBe("npm install miru3d");
});

test("a guide shows which part of it is read", async ({ page }) => {
  await page.goto("./docs/light-and-shadows.html");
  const here = page.locator(".here");
  await here.getByRole("link", { name: "Tone mapping" }).click();
  await expect(here.locator('[aria-current="location"]')).toHaveText("Tone mapping");
  await expect(page.getByRole("heading", { name: "Tone mapping" })).toBeInViewport();
});

for (const reducedMotion of ["reduce", "no-preference"] as const)
  test(`sheets and pages ${reducedMotion === "reduce" ? "do not move" : "move"} with ${reducedMotion}`, async ({
    page,
  }) => {
    await page.emulateMedia({ reducedMotion });
    await page.addInitScript(() => {
      addEventListener("pagereveal", (event) => {
        Object.assign(window, { slid: !!event.viewTransition });
      });
    });
    const moves = reducedMotion !== "reduce";
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("./", LOADED);
    for (const sheet of ["#site-menu", "#look", "#codes"]) {
      const seconds = await page
        .locator(sheet)
        .evaluate((e) =>
          Math.max(...getComputedStyle(e).transitionDuration.split(",").map(parseFloat)),
        );
      expect(seconds > 0, sheet).toBe(moves);
    }
    await menuButton(page).click();
    await menu(page).getByRole("link", { name: "All examples" }).click();
    await expect(page.locator("h1")).toHaveText("Examples");
    expect(await page.evaluate(() => (window as unknown as { slid: boolean }).slid)).toBe(moves);
  });
