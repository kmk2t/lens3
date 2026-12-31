// Editing: the screen on the page of packages/app, and what is saved on the page of tests/viewer.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { type Download, expect, type Locator, type Page, test } from "@playwright/test";
import {
  apply,
  join as join3,
  type Motion,
  STILL,
  type Vec,
} from "../packages/viewer/src/edit/math.ts";
import { read, twice, write } from "./twice.ts";

const fixture = (name: string) => join(import.meta.dirname, "../fixtures", name);

test.beforeEach(async ({ page }) => {
  page.on("pageerror", (e) => {
    throw e;
  });
  await page.goto("/");
});

const press = (page: Page, name: string) => page.getByRole("button", { name, exact: true }).click();
const open = async (page: Page, name: string) => {
  await page.locator("#files").setInputFiles(fixture(name));
  await expect(page.locator("body")).toHaveAttribute("data-screen", "model");
};
const edit = async (page: Page, name = "chair.glb") => {
  await open(page, name);
  await press(page, "Edit");
  await expect(page.locator("body")).toHaveAttribute("data-editing", "");
};
/** Drops a file on the page, without waiting for what comes of it. */
const drop = async (page: Page, name: string) => {
  const base64 = readFileSync(fixture(name)).toString("base64");
  const dataTransfer = await page.evaluateHandle(
    ([name = "", base64 = ""]) => {
      const data = new DataTransfer();
      const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
      data.items.add(new File([bytes], name));
      return data;
    },
    [name, base64],
  );
  await page.dispatchEvent("body", "drop", { dataTransfer });
};
/** A box of 20 × 50 × 50, whichever way is up */
const box = () => {
  const faces = [0, 1, 2].flatMap((axis) =>
    [0, 1].map((side) => {
      const corners = [
        [0, 0],
        [1, 0],
        [1, 1],
        [0, 1],
      ].map((c) => {
        const at = [...c.slice(0, axis), side, ...c.slice(axis)];
        return `vertex ${(at[0] ?? 0) * 20} ${(at[1] ?? 0) * 50} ${(at[2] ?? 0) * 50}`;
      });
      const [a, b, c, d] = side === axis % 2 ? corners.reverse() : corners;
      const face = (...v: unknown[]) =>
        `facet normal 0 0 0\nouter loop\n${v.join("\n")}\nendloop\nendfacet\n`;
      return face(a, b, c) + face(a, c, d);
    }),
  );
  return {
    ...{ name: "box.stl", mimeType: "" },
    buffer: Buffer.from(`solid box\n${faces.join("")}endsolid box\n`),
  };
};
/** An FBX in text: two boxes with the same material */
const boxes = () => {
  const corners = [0, 1, 2, 3, 4, 5, 6, 7].flatMap((i) => [i & 1, (i >> 1) & 1, i >> 2]);
  const faces = [
    [0, 2, 3, 1],
    [4, 5, 7, 6],
    [0, 1, 5, 4],
    [2, 6, 7, 3],
    [0, 4, 6, 2],
    [1, 3, 7, 5],
  ].flatMap(([a = 0, b = 0, c = 0, d = 0]) => [a, b, c, -d - 1]);
  const box = (id: number, x: number) => `
  Geometry: ${id}, "Geometry::box", "Mesh" {
    Vertices: *24 { a: ${corners} }
    PolygonVertexIndex: *24 { a: ${faces} }
    GeometryVersion: 124
  }
  Model: ${id + 1}, "Model::box ${id}", "Mesh" {
    Version: 232
    Properties70: { P: "Lcl Translation", "Lcl Translation", "", "A",${x},0,0 }
  }`;
  return `; FBX 7.4.0 project file
FBXHeaderExtension: {
  FBXHeaderVersion: 1003
  FBXVersion: 7400
}
Objects: {${box(10, 0)}${box(20, 2)}
  Material: 30, "Material::both", "" {
    Version: 102
    ShadingModel: "lambert"
    Properties70: { P: "DiffuseColor", "Color", "", "A",0.8,0.2,0.1 }
  }
}
Connections: {
  C: "OO",10,11
  C: "OO",20,21
  C: "OO",30,11
  C: "OO",30,21
  C: "OO",11,0
  C: "OO",21,0
}
`;
};
const field = (page: Page, name: string) => page.getByRole("spinbutton", { name, exact: true });
const enter = async (page: Page, name: string, value: string) => {
  await field(page, name).fill(value);
  await page.keyboard.press("Enter");
};
/** The box around everything in a GLB without uneven scales, from what its accessors say */
const boxOf = (glb: Uint8Array) => {
  const { json } = read(glb);
  const min = [Number.POSITIVE_INFINITY, Number.POSITIVE_INFINITY, Number.POSITIVE_INFINITY];
  const max = min.map((v) => -v);
  const visit = (i: number, outer: Motion) => {
    const { translation, rotation, scale = [1, 1, 1], mesh, children = [] } = json.nodes[i];
    const own: Motion = {
      move: translation ?? STILL.move,
      turn: rotation ?? STILL.turn,
      scale: scale[0],
    };
    const world = join3(outer, own);
    for (const p of json.meshes?.[mesh]?.primitives ?? []) {
      const { min: low, max: high } = json.accessors[p.attributes.POSITION];
      for (let k = 0; k < 8; k++) {
        const corner = [0, 1, 2].map((a) => ((k >> a) & 1 ? high : low)[a]);
        apply(world, corner as unknown as Vec).forEach((v, a) => {
          min[a] = Math.min(min[a] ?? 0, v);
          max[a] = Math.max(max[a] ?? 0, v);
        });
      }
    }
    for (const child of children) visit(child, world);
  };
  for (const root of json.scenes[json.scene ?? 0].nodes) visit(root, STILL);
  return { min, size: max.map((v, a) => v - (min[a] ?? 0)) };
};
/** 2,000 boxes in rows. One has a long name, and every other one has none. */
const many = () => {
  const { json, bin } = read(readFileSync(fixture("chair.glb")));
  const mesh = json.nodes.find((n: { mesh?: number }) => n.mesh !== undefined).mesh;
  json.nodes = Array.from({ length: 2000 }, (_, i) => ({
    ...(i === 0 ? { name: "A part with a very long name ".repeat(9).trim() } : {}),
    ...(i % 2 && { name: `Part number ${i}` }),
    ...{ mesh, translation: [(i % 50) * 1.5, Math.floor(i / 50) * 1.5, 0] },
  }));
  json.scenes = [{ nodes: json.nodes.map((_: unknown, i: number) => i) }];
  json.scene = 0;
  for (const key of ["animations", "skins", "cameras"]) delete json[key];
  return { name: "many.glb", mimeType: "", buffer: Buffer.from(write(json, bin)) };
};
/** Until the page has the answer too. It comes a moment after the question is no longer seen. */
const gone = (page: Page) => expect(page.locator("dialog")).toHaveCount(0);
const saved = async (download: Download) => readFileSync(await download.path());
const path = (page: Page) => page.locator("#edit .path button");
const undo = (page: Page) => page.getByRole("button", { name: "Undo", exact: true });
const isOff = (e: Locator) => expect(e).toHaveAttribute("aria-disabled", "true");
const isOn = (e: Locator) => expect(e).toHaveAttribute("aria-disabled", "false");

type Point = [x: number, y: number];
const middle = async (page: Page): Promise<Point> => {
  const box = await page.locator("#view").boundingBox();
  return box ? [box.x + box.width / 2, box.y + box.height / 2] : [0, 0];
};
/** Where a handle can be taken: near its end, away from the others */
const grip = (page: Page, name: string): Promise<Point> =>
  page.locator(`[data-handle="${name}"] .hit`).evaluate((e) => {
    if (e instanceof SVGPathElement) {
      const p = e.getPointAtLength(
        e.getTotalLength() * (e.closest("[data-handle^=arc]") ? 0.5 : 0.8),
      );
      const corner = (e.ownerSVGElement as SVGSVGElement).getBoundingClientRect();
      return [p.x + corner.x, p.y + corner.y];
    }
    const box = e.getBoundingClientRect();
    return [box.x + box.width / 2, box.y + box.height / 2];
  });
/** The place of the middle of the handles */
const place = (page: Page) => page.locator('[data-handle="free"]').getAttribute("transform");
/** What the arrows look like, which depends on the camera and on the place */
const arrows = (page: Page) =>
  page
    .locator('[data-handle^="axis"] .hit')
    .evaluateAll((all) => all.map((e) => e.getAttribute("d")).join());

/**
 * The model, without the buttons, which look different with the focus, and without the handles:
 * Chromium draws their edges a shade different in every other frame.
 */
async function look(page: Page): Promise<Buffer> {
  const show = (visibility: string) =>
    page.locator("#handles").evaluate((e: SVGElement, v) => {
      e.style.visibility = v;
    }, visibility);
  await show("hidden");
  const shot = () => page.screenshot({ clip: { x: 0, y: 70, width: 900, height: 640 } });
  let last = await shot();
  // The last frame can still be on its way.
  for (let next = await shot(); !next.equals(last); next = await shot()) last = next;
  await show("");
  return last;
}

async function drag(page: Page, [x, y]: Point, [dx, dy]: Point, steps = 4): Promise<void> {
  await page.mouse.move(x, y);
  await page.mouse.down();
  await page.mouse.move(x + dx, y + dy, { steps });
}

test("selects the part that is pressed, and shows where it is in the model", async ({ page }) => {
  const scripts: string[] = [];
  page.on("request", (r) => scripts.push(new URL(r.url()).pathname));
  await open(page, "chair.glb");
  expect(scripts.filter((p) => /\/edit\b/.test(p))).toEqual([]);
  await press(page, "Edit");
  await expect(page.getByText("Select a part to move, paint or delete it.")).toBeVisible();
  expect(scripts.filter((p) => /\/edit\b/.test(p))).toHaveLength(1);
  await expect(page.locator("#handles")).toBeHidden();
  await expect(page.getByRole("button", { name: "Close editor" })).toBeFocused();

  await page.mouse.click(...(await middle(page)));
  await expect(path(page)).toHaveText(["Whole model", "Furniture", "Chair", "Back"]);
  await expect(path(page).last()).toHaveAttribute("aria-pressed", "true");
  await expect(page.locator("#handles")).toBeVisible();
  await press(page, "Chair");
  await expect(path(page)).toHaveText(["Whole model", "Furniture", "Chair"]);
  await expect(page.getByRole("button", { name: "Delete the 6 chosen parts" })).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(path(page)).toHaveText(["Whole model"]);
  await expect(page.locator("#handles")).toBeHidden();

  await page.mouse.click(...(await middle(page)));
  await expect(path(page)).toHaveCount(4);
  await page.mouse.click(20, 700);
  await expect(path(page)).toHaveCount(1);
});

test("a pull next to the handles turns the view and moves nothing", async ({ page }) => {
  await edit(page);
  await page.mouse.click(...(await middle(page)));
  const before = await arrows(page);
  await drag(page, [60, 600], [80, 0]);
  await page.mouse.up();
  await expect.poll(() => arrows(page)).not.toBe(before);
  // Also when it starts on the part
  const [x, y] = await place(page).then((t) => (t?.match(/[\d.]+/g) ?? []).map(Number));
  await drag(page, [(x ?? 0) + 30, (y ?? 0) + 40], [60, 0]);
  await page.mouse.up();
  await isOff(undo(page));
  await expect(path(page)).toHaveCount(4);
});

test("every handle moves the part, and one undo takes a pull back", async ({ page }) => {
  await edit(page);
  await page.mouse.click(...(await middle(page)));
  const pulls: [handle: string, by: Point, says: RegExp | undefined][] = [
    ["axisX", [40, 0], /^X [+−]\d+\.\d+$/],
    ["axisY", [0, -40], /^Y \+\d+\.\d+$/],
    ["axisZ", [-30, 30], /^Z [+−]\d+\.\d+$/],
    ["arcX", [25, 25], /^−?\d+°$/],
    ["arcY", [40, 0], /^−?\d+°$/],
    ["arcZ", [25, 25], /^−?\d+°$/],
    ["scale", [-40, 40], /^1[1-9]\d%$/],
    ["free", [50, -30], undefined],
  ];
  for (const [handle, by, says] of pulls) {
    const before = await look(page);
    await drag(page, await grip(page, handle), by);
    const amount = page.locator("#handles .amount");
    if (says) await expect(amount, handle).toHaveText(says);
    else await expect(amount).toBeHidden();
    await page.mouse.up();
    await expect(amount).toBeHidden();
    await isOn(undo(page));
    await expect(page).toHaveTitle("● chair.glb – lens3");
    await expect.poll(async () => before.equals(await look(page)), handle).toBe(false);
    await undo(page).click();
    await isOff(undo(page));
    await expect.poll(async () => before.equals(await look(page)), handle).toBe(true);
    await expect(page).toHaveTitle("chair.glb – lens3");
  }
});

test("an arrow that is pulled past the end of its axis does not turn around", async ({ page }) => {
  await edit(page);
  await page.mouse.click(...(await middle(page)));
  const arrow = async () => {
    const [fromX, fromY] = await grip(page, "free");
    const tip = page.locator('[data-handle="axisZ"] .hit');
    const [x, y] = await tip.evaluate((e: SVGPathElement): Point => {
      const p = e.getPointAtLength(e.getTotalLength() - 4);
      const corner = (e.ownerSVGElement as SVGSVGElement).getBoundingClientRect();
      return [p.x + corner.x, p.y + corner.y];
    });
    return { x, y, dx: x - fromX, dy: y - fromY, long: Math.hypot(x - fromX, y - fromY) };
  };
  // Looks nearly along the axis, so that the point where it ends in the distance is on the page
  for (let i = 0; i < 60; i++) {
    const { dx, dy, long } = await arrow();
    if (long < 46) break;
    await drag(page, [500, 640], [Math.sign(dx) * -8, Math.sign(dy) * -4]);
    await page.mouse.up();
  }
  const { x, y, dx, dy, long } = await arrow();
  expect(long).toBeLessThan(46);
  await page.mouse.move(x, y);
  await page.mouse.down();
  for (let far = 60; far <= 660; far += 60) {
    const to: Point = [x - (dx / long) * far, y - (dy / long) * far];
    await page.mouse.move(...to);
    // Behind the eye, there would be no handles.
    await expect(page.locator("#handles"), String(far)).toBeVisible();
    await expect(page.locator("#handles .amount"), String(far)).toHaveText(/^Z −/);
  }
});

test("Escape during a pull puts the part back", async ({ page }) => {
  await edit(page);
  await page.mouse.click(...(await middle(page)));
  const before = await place(page);
  await drag(page, await grip(page, "axisY"), [0, -50]);
  await expect.poll(() => place(page)).not.toBe(before);
  // Nothing else happens while something is pulled.
  await page.keyboard.press("ControlOrMeta+z");
  await expect(page.locator("#handles .amount")).toBeVisible();
  await page.keyboard.press("Escape");
  expect(await place(page)).toBe(before);
  await page.mouse.move(300, 300);
  await page.mouse.up();
  expect(await place(page)).toBe(before);
  await isOff(undo(page));
  await expect(path(page)).toHaveCount(4);
});

test("turns stop at every 15 degrees, with Shift only there", async ({ page }) => {
  await edit(page);
  await page.mouse.click(...(await middle(page)));
  await page.keyboard.down("Shift");
  const [x, y] = await grip(page, "arcY");
  await page.mouse.move(x, y);
  await page.mouse.down();
  for (const by of [8, 16, 24, 32, 40, 48]) {
    await page.mouse.move(x + by, y);
    const text = await page.locator("#handles .amount").textContent();
    expect(Math.abs(Number.parseInt((text || "0").replace("−", "-"), 10) % 15)).toBe(0);
  }
  await page.mouse.up();
  await page.keyboard.up("Shift");
});

test("keys, a quarter turn, and an edit that goes on later", async ({ page }) => {
  await edit(page);
  await press(page, "Turn 90° Y");
  await isOn(undo(page));
  await page.keyboard.press("ControlOrMeta+z");
  await isOff(undo(page));
  await page.keyboard.press("ControlOrMeta+Shift+z");
  await isOn(undo(page));
  await expect(page.locator(".tools.editing .unsaved")).toBeVisible();
  await press(page, "Close editor");
  await expect(page.getByRole("button", { name: "Edit", exact: true })).toBeFocused();
  await expect(page.locator(".tools:not(.editing) .unsaved")).toHaveText("Unsaved");
  await expect(page.locator("#edit")).toBeHidden();
  await expect(page.locator("#info")).toBeVisible();
  await expect(page).toHaveTitle("● chair.glb – lens3");
  await press(page, "Edit");
  await isOn(undo(page));
  const download = page.waitForEvent("download");
  await page.keyboard.press("ControlOrMeta+s");
  expect((await download).suggestedFilename()).toBe("chair-edited.glb");
  await expect(page).toHaveTitle("chair.glb – lens3");
  await isOff(page.getByRole("button", { name: "Save as GLB" }));
  // Another model has edits of its own.
  await undo(page).click();
  await expect(page).toHaveTitle("● chair.glb – lens3");
  await page.locator("#files").setInputFiles(fixture("quad.glb"));
  await press(page, "Don’t save");
  await expect(page).toHaveTitle("quad.glb – lens3");
  await expect(page.locator("#edit")).toBeHidden();
  await press(page, "Edit");
  await expect(page.getByText("This model is one shape, so it moves as a whole.")).toBeVisible();
  await expect(page.locator("#handles")).toBeVisible();
  await isOff(undo(page));
});

test("an STL on its side is turned, put on the floor and resized", async ({ page }) => {
  await page.locator("#files").setInputFiles(box());
  await press(page, "Edit");
  await expect(page.locator("#edit h2")).toHaveText([
    ...["Position (no unit)", "Turn 90°", "Size (no unit)"],
  ]);
  await expect(field(page, "Size")).toHaveValue("50");
  await press(page, "Turn 90° Z");
  await press(page, "Put on the floor");
  await expect(field(page, "Position Y")).toHaveValue("10");
  // It stays on the floor.
  await enter(page, "Size", "125");
  await expect(field(page, "Position Y")).toHaveValue("25");
  await press(page, "Save as GLB");
  const download = page.waitForEvent("download");
  await page.getByRole("dialog").getByRole("button", { name: "Save as GLB" }).click();
  const { min, size } = boxOf(await saved(await download));
  for (const [i, mm] of [125, 50, 125].entries()) {
    expect(Math.abs((size[i] ?? 0) / (mm / 1000) - 1)).toBeLessThan(0.001);
  }
  expect(Math.abs(min[1] ?? 1)).toBeLessThan(1e-6);
});

test("a number that cannot be is not taken, and keys are for the field", async ({ page }) => {
  await edit(page);
  await page.mouse.click(...(await middle(page)));
  await expect(path(page).last()).toHaveText("Back");
  const before = await place(page);
  for (const name of ["Size", "Position X"]) {
    const input = field(page, name);
    const value = await input.inputValue();
    expect(value).toMatch(/^-?[\d.]+$/);
    for (const wrong of ["", "e", "-", ...(name === "Size" ? ["0", "-2"] : [])]) {
      await input.click();
      await page.keyboard.press("ControlOrMeta+a");
      await page.keyboard.press("Delete");
      await page.keyboard.type(wrong);
      await page.keyboard.press("Enter");
      await expect(input, `${name} ${wrong}`).toHaveValue(value);
    }
    // Escape forgets what was written, and leaves the part selected.
    await page.keyboard.press("ControlOrMeta+a");
    await page.keyboard.type("7");
    await page.keyboard.press("Escape");
    await expect(input).toHaveValue(value);
  }
  await isOff(undo(page));
  await expect(path(page).last()).toHaveText("Back");
  expect(await place(page)).toBe(before);

  await enter(page, "Position X", "3");
  await isOn(undo(page));
  const moved = await place(page);
  expect(moved).not.toBe(before);
  // While something is written, undo is for the text.
  const input = field(page, "Position X");
  await input.press("End");
  await page.keyboard.type("45");
  await page.keyboard.press("ControlOrMeta+z");
  await expect(input).toHaveValue("3");
  await expect(input).toBeFocused();
  await page.keyboard.press("Backspace");
  expect(await place(page)).toBe(moved);
  await isOn(undo(page));
  await page.keyboard.press("Escape");
  await expect(input).toHaveValue("3");
  // Then it is for the part again.
  await page.keyboard.press("ControlOrMeta+z");
  await isOff(undo(page));
  expect(await place(page)).toBe(before);
  await expect(path(page).last()).toHaveText("Back");
});

test("arrows change a number in one step, however long they are held", async ({ page }) => {
  await edit(page);
  const input = field(page, "Position Y");
  const value = Number(await input.inputValue());
  await input.focus();
  for (let i = 0; i < 3; i++) await page.keyboard.down("ArrowUp");
  await isOff(undo(page));
  await page.keyboard.up("ArrowUp");
  await isOn(undo(page));
  expect(Number(await input.inputValue())).toBeGreaterThan(value);
  await page.keyboard.press("ControlOrMeta+z");
  await isOff(undo(page));
  await expect(input).toHaveValue(String(value));
});

test("Shift selects several parts, which move together", async ({ page }) => {
  await edit(page);
  const list = page.locator("#edit .parts");
  await list.getByRole("button", { name: "Back", exact: true }).click();
  await expect(list.locator('[aria-pressed="true"]')).toHaveText(["Back"]);
  await list.getByRole("button", { name: "Seat", exact: true }).click({ modifiers: ["Shift"] });
  await expect(list.locator('[aria-pressed="true"]')).toHaveText(["Seat", "Back"]);
  await list.getByRole("button", { name: "Back", exact: true }).click();
  await expect(list.locator('[aria-pressed="true"]')).toHaveText(["Back"]);
  const [x, y] = await grip(page, "free");
  await page.keyboard.press("Escape");
  // The seat is seen below the back.
  let below = y;
  await expect(async () => {
    below += 12;
    await page.mouse.click(x, below);
    const last = await path(page).last().textContent({ timeout: 100 });
    expect(["Back", "Whole model"]).not.toContain(last);
  }).toPass({ intervals: [50] });
  const second = await path(page).last().textContent();
  await page.keyboard.down("Shift");
  await page.mouse.click(x, y);
  await expect(path(page)).toHaveText(["Whole model", "The 2 chosen parts"]);
  // Next to the model, Shift keeps what is selected.
  await page.mouse.click(20, 700);
  await expect(path(page)).toHaveCount(2);
  await page.mouse.click(x, y);
  await expect(path(page).last()).toHaveText(second ?? "");
  await page.mouse.click(x, y);
  await page.keyboard.up("Shift");
  await expect(path(page).last()).toHaveText("The 2 chosen parts");
  await enter(page, "Position X", "2");
  const download = page.waitForEvent("download");
  await page.keyboard.press("ControlOrMeta+s");
  const [before, after] = [readFileSync(fixture("chair.glb")), await saved(await download)];
  const [old, now] = [read(before).json.nodes, read(after).json.nodes];
  const moved = now.flatMap((n: { name: string; translation?: number[] }, i: number) => {
    const by = [0, 1, 2].map((a) => (n.translation?.[a] ?? 0) - (old[i].translation?.[a] ?? 0));
    return Math.hypot(...by) > 1e-6 ? [{ name: n.name, by }] : [];
  });
  expect(moved.map((m: { name: string }) => m.name).sort()).toEqual(["Back", second].sort());
  for (const a of [0, 1, 2]) expect(moved[0].by[a]).toBeCloseTo(moved[1].by[a], 5);
  await undo(page).click();
  await isOff(undo(page));
  await expect(path(page).last()).toHaveText("The 2 chosen parts");
  await press(page, "Delete the 2 chosen parts");
  await expect(list.getByRole("button", { name: "Back", exact: true })).toHaveCount(0);
});

test("a part is chosen, moved, taken back and saved without a mouse", async ({
  page,
  browserName,
}) => {
  await edit(page);
  const { keyboard } = page;
  const focused = page.locator(":focus");
  // In Safari, Tab alone goes only to the fields.
  const keys = browserName === "webkit" ? "Alt+Tab" : "Tab";
  const tab = async (name: string) => {
    for (let i = 0; i < 40; i++) {
      await keyboard.press(keys);
      const now = await focused.evaluate(
        (e) => e.getAttribute("aria-label") ?? e.textContent?.trim(),
      );
      if (now === name) return;
    }
    throw new Error(`Tab does not get to ${name}`);
  };
  await tab("Back");
  await keyboard.press("Enter");
  await expect(path(page).last()).toHaveText("Back");
  await expect(path(page).last()).toBeFocused();
  await expect(page.locator('#edit .parts [aria-pressed="true"]')).toHaveText(["Back"]);
  await tab("Position X");
  await keyboard.press("ControlOrMeta+a");
  await keyboard.type("1.5");
  await keyboard.press("Enter");
  await isOn(undo(page));
  await expect(field(page, "Position X")).toHaveValue("1.5");
  await keyboard.press("ControlOrMeta+z");
  await isOff(undo(page));
  await keyboard.press("ControlOrMeta+Shift+z");
  await isOn(undo(page));
  const download = page.waitForEvent("download");
  await keyboard.press("ControlOrMeta+s");
  expect((await download).suggestedFilename()).toBe("chair-edited.glb");
});

test("a file from another place is saved only when the model uses it, and both are said", async ({
  page,
}) => {
  const model = JSON.parse(readFileSync(fixture("outside/outside.gltf"), "utf8"));
  const secret = "C:/Users/me/secret.png";
  model.images.push({ uri: secret });
  const png = readFileSync(fixture("outside/images/four colors.png"));
  // One byte more, to know them apart
  const other = Buffer.concat([png, Buffer.from([7])]);
  const files = Object.entries({
    "outside.gltf": Buffer.from(JSON.stringify(model)),
    "outside.bin": readFileSync(fixture("outside/outside.bin")),
    "four colors.png": png,
    "secret.png": other,
  }).map(([name, buffer]) => ({ name, mimeType: "", buffer }));
  await page.locator("#files").setInputFiles(files);
  await expect(page.locator("#elsewhere")).toContainText("secret.png");
  await press(page, "Edit");
  const said = page.locator("#edit .ignored");
  await expect(said).toContainText("saved with the model: four colors.png");
  await expect(said).toContainText("nothing uses it: secret.png");
  await page.keyboard.press("ControlOrMeta+a");
  await page.locator("#edit .three button").first().click();
  const download = page.waitForEvent("download");
  await page.keyboard.press("ControlOrMeta+s");
  const { json, bin } = read(await saved(await download));
  expect(json.images.map((i: { uri?: string }) => i.uri)).toEqual([undefined, secret]);
  expect(Buffer.from(bin).includes(png)).toBe(true);
  expect(Buffer.from(bin).includes(other)).toBe(false);
});

test("a VRM is saved as a VRM, and the button says so", async ({ page }) => {
  const buffer = readFileSync(fixture("chair.glb"));
  await page.locator("#files").setInputFiles({ name: "chair.vrm", mimeType: "", buffer });
  await press(page, "Edit");
  await press(page, "Turn 90° Y");
  const download = page.waitForEvent("download");
  await press(page, "Save as VRM");
  expect((await download).suggestedFilename()).toBe("chair-edited.vrm");
  await press(page, "Close editor");
  await press(page, "日本語");
  await press(page, "編集");
  await expect(page.getByRole("button", { name: "VRM で保存" })).toBeVisible();
});

test("2,000 parts and long names fit, and a pull leaves the panel alone", async ({ page }) => {
  await page.locator("#files").setInputFiles(many());
  await press(page, "Edit");
  const panel = page.locator("#edit");
  const items = panel.locator(".parts li button");
  await expect(items).toHaveCount(200);
  await expect(panel.getByText("and 1800 more")).toBeVisible();
  await press(page, "Show 200 more");
  await expect(items).toHaveCount(400);
  await expect(items.nth(200)).toBeFocused();
  await items.nth(300).click();
  await page.keyboard.press("Escape");
  await expect(items).toHaveCount(400);
  await expect(panel.getByText("and 1600 more")).toBeVisible();
  // The third part is the first one without a name.
  await expect(items.nth(2)).toHaveText("Part 3");
  const fits = () => panel.evaluate((e) => e.scrollWidth <= e.clientWidth);
  expect(await fits()).toBe(true);
  const [first, second] = [await items.nth(0).boundingBox(), await items.nth(1).boundingBox()];
  expect(first?.height).toBe(second?.height);
  await items.nth(0).click();
  await expect(path(page).last()).toHaveText(/^A part with a very long name/);
  expect(await fits()).toBe(true);
  await page.keyboard.press("Escape");
  await page.mouse.click(...(await middle(page)));
  if ((await path(page).count()) < 2) await items.nth(2).click();
  // Wherever in the list the part that was chosen on the model is.
  const chosen = (await path(page).last().textContent()) ?? "";
  await expect(panel.locator('.parts [aria-pressed="true"]')).toHaveText([chosen]);
  await panel.evaluate((e) => {
    const all = { childList: true, subtree: true, attributes: true, characterData: true };
    new MutationObserver((_, observer) => {
      observer.disconnect();
      e.setAttribute("data-changed", "");
    }).observe(e, all);
  });
  await drag(page, await grip(page, "free"), [60, 20], 20);
  await expect(panel).not.toHaveAttribute("data-changed");
  await page.mouse.up();
  await expect(panel).toHaveAttribute("data-changed");
  await undo(page).click();
  await isOff(undo(page));
});

test("a phone has no numbers and no list", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await edit(page);
  await expect(page.getByRole("button", { name: "Put on the floor" })).toBeVisible();
  await expect(page.getByRole("spinbutton")).toHaveCount(0);
  await expect(page.locator("#edit .parts")).toBeHidden();
});

test("deletes a part with the button and the keys, and takes it back", async ({ page }) => {
  await edit(page);
  const trash = page.getByRole("button", { name: "Delete part" });
  await expect(trash).toBeHidden();
  // Nothing is selected, so there is nothing to delete.
  await page.keyboard.press("Delete");
  await isOff(undo(page));
  const at = await middle(page);
  const before = await look(page);
  for (const way of ["button", "Delete", "Backspace"]) {
    await page.mouse.click(...at);
    await expect(path(page).last()).toHaveText("Back");
    if (way === "button") {
      await trash.focus();
      await page.keyboard.press("Enter");
      await expect(path(page).last()).toBeFocused();
    } else await page.keyboard.press(way);
    await expect(path(page)).toHaveText(["Whole model"]);
    await expect(page.locator("#said")).toHaveText("Deleted Back.");
    await expect(trash).toBeHidden();
    await expect(page.locator("#handles")).toBeHidden();
    // What is seen there now is behind it.
    await page.mouse.click(...at);
    if ((await path(page).count()) > 1) await expect(path(page).last()).not.toHaveText("Back");
    await page.keyboard.press("Escape");
    expect(before.equals(await look(page))).toBe(false);
    await undo(page).click();
    await isOff(undo(page));
    await expect(page.locator("#said")).toHaveText("Undone.");
    expect(before.equals(await look(page))).toBe(true);
  }
});

test("does not save a model without parts, and says why", async ({ page }) => {
  await edit(page, "quad.glb");
  const save = page.getByRole("button", { name: "Save as GLB" });
  const why = page.locator("#edit").getByText("There are no parts left to save.");
  await page.mouse.click(...(await middle(page)));
  await page.keyboard.press("Delete");
  await expect(why).toBeVisible();
  await isOff(save);
  await expect(save).toHaveAccessibleDescription("There are no parts left to save.");
  await expect(page.locator("#handles")).toBeHidden();
  await expect(page.getByRole("button", { name: "Turn 90° Y" })).toBeHidden();
  // Nothing was saved, so the page still has it.
  await drop(page, "chair.glb");
  await page.getByRole("dialog").getByRole("button", { name: "Save as GLB" }).click();
  await gone(page);
  await expect(page.locator("#error")).toContainText("There are no parts left to save.");
  await expect(page).toHaveTitle("● quad.glb – lens3");
  await undo(page).click();
  await expect(why).toBeHidden();
  await expect(page.getByRole("button", { name: "Turn 90° Y" })).toBeVisible();
  await expect(save).toHaveAccessibleDescription("");
});

test("a slider is one step, however far it is pulled", async ({ page }) => {
  await edit(page);
  await page.mouse.click(...(await middle(page)));
  const slider = page.getByRole("slider", { name: "Metal" });
  const before = await look(page);
  const value = await slider.inputValue();
  const box = await slider.boundingBox();
  if (!box) throw new Error("no slider");
  const y = box.y + box.height / 2;
  await page.mouse.move(box.x + 8, y);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width - 1, y, { steps: 12 });
  await expect(slider).toHaveValue("1");
  const pulled = await look(page);
  expect(before.equals(pulled)).toBe(false);
  // It is only shown until it is let go.
  await isOff(undo(page));
  await page.mouse.up();
  await isOn(undo(page));
  expect(pulled.equals(await look(page))).toBe(true);
  await undo(page).click();
  await isOff(undo(page));
  await expect(slider).toHaveValue(value);
  expect(before.equals(await look(page))).toBe(true);
  // So is a key that is held down.
  const rough = page.getByRole("slider", { name: "Roughness" });
  const start = await rough.inputValue();
  await rough.focus();
  for (let i = 0; i < 5; i++) await page.keyboard.down("ArrowLeft");
  await page.keyboard.up("ArrowLeft");
  await expect(rough).not.toHaveValue(start);
  await isOn(undo(page));
  await undo(page).click();
  await isOff(undo(page));
  await expect(rough).toHaveValue(start);
});

test("paints only the part, until all with the material are chosen", async ({ page }) => {
  await edit(page);
  await page.mouse.click(...(await middle(page)));
  const one = page.getByRole("button", { name: "Only this part" });
  const all = page.getByRole("button", { name: "All 2 with this material" });
  const color = page.getByLabel("Color");
  await expect(page.getByRole("group", { name: "Material: fabric" })).toBeVisible();
  await expect(one).toHaveAttribute("aria-pressed", "true");
  await expect(all).toHaveAttribute("aria-pressed", "false");
  const before = await color.inputValue();
  await color.fill("#2060ff");
  const only = await look(page);
  await undo(page).click();
  await expect(color).toHaveValue(before);
  await all.click();
  await expect(one).toHaveAttribute("aria-pressed", "false");
  await expect(all).toHaveAttribute("aria-pressed", "true");
  await color.fill("#2060ff");
  expect(only.equals(await look(page))).toBe(false);
  // Both are in the group, so there is nothing to choose.
  await press(page, "Chair");
  await expect(page.getByRole("group", { name: "Material: fabric" })).toBeVisible();
  await expect(all).toBeHidden();
  await expect(color.first()).toHaveValue("#2060ff");
});

test("shows only what a material has", async ({ page }) => {
  await edit(page, "old-material.glb");
  await page.mouse.click(...(await middle(page)));
  await expect(page.getByLabel("Color")).toBeVisible();
  await expect(page.getByLabel("Use the image")).toBeChecked();
  await expect(page.getByLabel("Roughness")).toBeVisible();
  await expect(page.getByLabel("Metal")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Only this part" })).toHaveCount(0);
  await page.locator("#files").setInputFiles(fixture("tube.pcd"));
  await expect(page).toHaveTitle("tube.pcd – lens3");
  await press(page, "Edit");
  await page.keyboard.press("Tab");
  await expect(page.locator("#edit .material")).toHaveCount(0);
});

test("says what moves with a part, and what is kept", async ({ page }) => {
  await edit(page, "bones.glb");
  await page.mouse.click(...(await middle(page)));
  await expect(page.getByText("Bones move this part, so everything")).toBeVisible();
  await expect(page.getByText("Not shown, but kept when you save:")).toBeHidden();
  await page.setViewportSize({ width: 390, height: 844 });
  await press(page, "Numbers");
  await expect(page.getByText("Bones move this part, so everything")).toBeVisible();
});

test("after the WASM stopped, nothing is offered that cannot be done", async ({ page }) => {
  // Every call into the WASM stops as a trap does, once `boom` is set.
  await page.addInitScript(() => {
    type Made = WebAssembly.WebAssemblyInstantiatedSource | WebAssembly.Instance;
    const wrap = (instance: WebAssembly.Instance) => {
      const exports: Record<string, unknown> = {};
      for (const [name, value] of Object.entries(instance.exports)) {
        exports[name] =
          typeof value === "function"
            ? (...all: unknown[]) => {
                if ("boom" in globalThis) throw new WebAssembly.RuntimeError("unreachable");
                return value(...all);
              }
            : value;
      }
      return { exports };
    };
    for (const name of ["instantiate", "instantiateStreaming"] as const) {
      const real = WebAssembly[name] as (...all: unknown[]) => Promise<Made>;
      Object.assign(WebAssembly, {
        [name]: async (...all: unknown[]) => {
          const made = await real(...all);
          return "instance" in made ? { module: made.module, instance: wrap(made.instance) } : made;
        },
      });
    }
  });
  // What a page still loads when it goes away fails in WebKit, and a failure ends the test.
  await open(page, "chair.glb");
  await page.reload();
  await edit(page);
  await page.locator("#edit .three button").first().click();
  await isOn(undo(page));
  await drop(page, "quad.glb");
  await expect(page.getByRole("dialog")).toBeVisible();
  await page.evaluate(() => Object.assign(globalThis, { boom: true }));
  // A resize draws the next picture, which is the next call into the WASM.
  await page.setViewportSize({ width: 1000, height: 700 });
  const alert = page.getByRole("alert").filter({ hasText: "lens3 stopped on this file" });
  await expect(alert).toContainText("can no longer be saved");
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await isOff(undo(page));
  await isOff(page.getByRole("button", { name: "Save as GLB" }));
  await drop(page, "quad.glb");
  await expect(alert.getByRole("button")).toHaveText(["Reload"]);
  await expect(alert.getByRole("button")).toBeFocused();
  await expect(alert.getByRole("button")).toHaveAccessibleDescription(/can no longer be saved/);
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page).toHaveTitle("● chair.glb – lens3");
});

test("says what of a CAD file is not part of a GLB", async ({ page }) => {
  await edit(page, "bracket.step");
  const text = "Dimensions and the steps of the CAD file are not part of a GLB.";
  await expect(page.locator("#edit")).toContainText(text);
});

test("asks before another file takes the place of changes", async ({ page }) => {
  await edit(page);
  await press(page, "Turn 90° Y");
  const question = page.getByRole("dialog", { name: "Save your changes?" });
  const ask = async () => {
    await drop(page, "quad.glb");
    await expect(question).toContainText("Your original file is not changed.");
    await expect(question.getByRole("button", { name: "Save as GLB" })).toBeFocused();
  };
  const stays = async () => {
    await gone(page);
    await expect(page).toHaveTitle("● chair.glb – lens3");
    await expect(page.locator("body")).toHaveAttribute("data-editing", "");
    await isOn(undo(page));
  };
  await ask();
  await page.keyboard.press("Escape");
  await stays();
  await ask();
  // The last file that comes is the one that is opened.
  await drop(page, "balls.glb");
  await expect(question).toHaveCount(1);
  await press(page, "Keep editing");
  await stays();
  await ask();
  await press(page, "Don’t save");
  await expect(page).toHaveTitle("quad.glb – lens3");

  await edit(page);
  await press(page, "Turn 90° Y");
  await ask();
  await drop(page, "balls.glb");
  const download = page.waitForEvent("download");
  await question.getByRole("button", { name: "Save as GLB" }).click();
  expect((await download).suggestedFilename()).toBe("chair-edited.glb");
  await expect(page).toHaveTitle("balls.glb – lens3");
});

test("asks nothing when there is nothing to lose", async ({ page }) => {
  // What a browser asks with this event cannot be seen from the page.
  const asks = () =>
    page.evaluate(() => !dispatchEvent(new Event("beforeunload", { cancelable: true })));
  const opens = async (name: string) => {
    expect(await asks()).toBe(false);
    await drop(page, name);
    await expect(page).toHaveTitle(`${name} – lens3`);
    await expect(page.getByRole("dialog")).toHaveCount(0);
  };
  await edit(page);
  await opens("quad.glb");
  await press(page, "Edit");
  await press(page, "Turn 90° Y");
  expect(await asks()).toBe(true);
  await undo(page).click();
  await opens("chair.glb");
  await press(page, "Edit");
  await press(page, "Turn 90° Y");
  expect(await asks()).toBe(true);
  const download = page.waitForEvent("download");
  await press(page, "Save as GLB");
  await download;
  await opens("quad.glb");
});

test("the browser asks before the page is closed", async ({ page }) => {
  await edit(page);
  await press(page, "Turn 90° Y");
  const dialog = page.waitForEvent("dialog");
  await page.close({ runBeforeUnload: true });
  expect((await dialog).type()).toBe("beforeunload");
  await (await dialog).accept();
});

test("asks once what the numbers of a file stand for", async ({ page }) => {
  await page.locator("#files").setInputFiles(box());
  await expect(page).toHaveTitle("box.stl – lens3");
  await press(page, "Edit");
  await press(page, "Turn 90° Y");
  const question = page.getByRole("dialog", { name: "What are the numbers in this file?" });
  const size = question.getByRole("status");
  const save = () => page.locator('[data-do="saveGlb"]').click();
  await save();
  await expect(question.getByRole("radio", { name: "mm", exact: true })).toBeFocused();
  await expect(size).toHaveText("Height 50 mm");
  await question.getByRole("radio", { name: "cm", exact: true }).click();
  await expect(size).toHaveText("Height 50 cm");
  await question.getByRole("radio", { name: "inches" }).click();
  await expect(size).toHaveText("Height 50 inches");
  await page.keyboard.press("Escape");
  await gone(page);
  await expect(page).toHaveTitle("● box.stl – lens3");

  await save();
  await expect(size).toHaveText("Height 50 inches");
  await question.getByRole("radio", { name: "mm", exact: true }).click();
  const first = page.waitForEvent("download");
  await question.getByRole("button", { name: "Save as GLB" }).click();
  const buffer = await saved(await first);
  await expect(page).toHaveTitle("box.stl – lens3");
  await press(page, "Turn 90° Y");
  const second = page.waitForEvent("download");
  await save();
  await second;
  await expect(question).toHaveCount(0);

  await page.locator("#files").setInputFiles({ name: "saved.glb", mimeType: "", buffer });
  await expect(page).toHaveTitle("saved.glb – lens3");
  await expect(page.locator("#facts")).toContainText("5.00 × 5.00 × 2.00 cm");
});

for (const name of ["chair.glb", "tube.fbx"]) {
  test(`does not ask for the unit of ${name}`, async ({ page }) => {
    await edit(page, name);
    await press(page, "Turn 90° Y");
    const download = page.waitForEvent("download");
    await press(page, "Save as GLB");
    await download;
    await expect(page.getByRole("dialog")).toHaveCount(0);
  });
}

test("does not edit splats, and says so", async ({ page }) => {
  await open(page, "splats.ply");
  const button = page.getByRole("button", { name: "Edit", exact: true });
  await isOff(button);
  await button.click({ force: true });
  await expect(page.getByRole("alert")).toContainText("Gaussian splats cannot be edited.");
  await expect(page.locator("body")).not.toHaveAttribute("data-editing");
});

test("keeps the edits when the GPU goes away and comes back", async ({ page }) => {
  await edit(page);
  await page.mouse.click(...(await middle(page)));
  const before = await look(page);
  await drag(page, await grip(page, "axisX"), [60, 0]);
  await page.mouse.up();
  await isOn(undo(page));
  await press(page, "All 2 with this material");
  await page.getByLabel("Color").fill("#2060ff");
  await page.keyboard.press("Delete");
  const edited = await look(page);
  expect(before.equals(edited)).toBe(false);
  await page.locator("#view").evaluate(async (e: HTMLCanvasElement) => {
    const lose = e.getContext("webgl2")?.getExtension("WEBGL_lose_context");
    const lost = new Promise((done) => e.addEventListener("webglcontextlost", done));
    lose?.loseContext();
    await lost;
    // The browser gives nothing back before the event is over.
    await new Promise((done) => setTimeout(done, 50));
    lose?.restoreContext();
  });
  await expect.poll(async () => edited.equals(await look(page))).toBe(true);
  for (let i = 0; i < 3; i++) await undo(page).click();
  await page.mouse.click(...(await middle(page)));
  await expect.poll(async () => before.equals(await look(page))).toBe(true);
});

test.describe("on a phone", () => {
  test.use({ viewport: { width: 390, height: 844 }, hasTouch: true });

  test("selects, moves, takes back and saves with a finger", async ({ page, browserName }) => {
    await open(page, "chair.glb");
    await page.getByRole("button", { name: "Edit", exact: true }).tap();
    await expect(page.locator("body")).toHaveAttribute("data-editing", "");
    await page.touchscreen.tap(...(await middle(page)));
    await expect(path(page).last()).toHaveText("Back");
    // Without scrolling the sheet
    const trash = page.getByRole("button", { name: "Delete part" });
    await expect(trash).toBeInViewport({ ratio: 1 });
    await trash.tap();
    await expect(path(page)).toHaveCount(1);
    await undo(page).tap();
    await isOff(undo(page));
    await page.touchscreen.tap(...(await middle(page)));
    const [x, y] = await grip(page, "axisY");
    if (browserName === "chromium") {
      const cdp = await page.context().newCDPSession(page);
      const touch = (type: "touchStart" | "touchMove" | "touchEnd", ...touchPoints: Point[]) =>
        cdp.send("Input.dispatchTouchEvent", {
          type,
          touchPoints: touchPoints.map(([x, y], id) => ({ x, y, id })),
        });
      await touch("touchStart", [x, y]);
      await touch("touchMove", [x, y - 20]);
      // A second finger changes nothing.
      const view = await arrows(page);
      await touch("touchStart", [x, y - 20], [200, 100]);
      await touch("touchMove", [x, y - 20], [100, 160]);
      expect(await arrows(page)).toBe(view);
      await touch("touchMove", [x, y - 40], [100, 160]);
      await touch("touchEnd");
    } else {
      // There is no way to pull with a finger here.
      await drag(page, [x, y], [0, -40]);
      await page.mouse.up();
    }
    await isOn(undo(page));
    await undo(page).tap();
    await isOff(undo(page));
    await page.getByRole("button", { name: "Redo" }).tap();
    const download = page.waitForEvent("download");
    await page.getByRole("button", { name: "Save as GLB" }).tap();
    const file = await (await download).path();
    await expect(page).toHaveTitle("chair.glb – lens3");
    await page.locator("#files").setInputFiles({
      name: "again.glb",
      mimeType: "",
      buffer: await import("node:fs/promises").then((fs) => fs.readFile(file)),
    });
    await expect(page).toHaveTitle("again.glb – lens3");
  });
});

test("the three headings are not cut and are equally high at 320 px", async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 640 });
  await edit(page);
  const boxes = await page.locator("#edit .folds > button").evaluateAll((all) =>
    all.map((e) => ({
      cut: e.scrollWidth > e.clientWidth || e.scrollHeight > e.clientHeight,
      height: e.getBoundingClientRect().height,
    })),
  );
  expect(boxes.map((b) => b.cut)).toEqual([false, false, false]);
  expect(new Set(boxes.map((b) => b.height)).size).toBe(1);
});

test("a phone selects several parts without Shift", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await edit(page);
  const panel = page.locator("#edit");
  await panel.getByRole("button", { name: "Parts", exact: true }).click();
  const list = panel.locator(".parts");
  const part = (name: string) => list.getByRole("button", { name, exact: true });
  const several = part("Select several");
  await expect(several).toHaveAttribute("aria-pressed", "false");
  // Next to the heading: the list does not start a row lower for it.
  const rows = await Promise.all([several, list.getByRole("heading")].map((e) => e.boundingBox()));
  expect(
    Math.abs(
      (rows[0]?.y ?? 0) +
        (rows[0]?.height ?? 0) / 2 -
        (rows[1]?.y ?? 0) -
        (rows[1]?.height ?? 0) / 2,
    ),
  ).toBeLessThan(2);
  await several.click();
  await expect(several).toHaveAttribute("aria-pressed", "true");
  await part("Back").click();
  await part("Seat").click();
  await expect(list.locator('li [aria-pressed="true"]')).toHaveText(["Seat", "Back"]);
  await expect(path(page)).toHaveText(["Whole model", "The 2 chosen parts"]);
  await part("Seat").click();
  await expect(list.locator('li [aria-pressed="true"]')).toHaveText(["Back"]);
  // The handles are not over the next part.
  await expect(page.locator("[data-handle]").first()).toBeHidden();
  // It ends with the list, which is where it shows.
  await panel.getByRole("button", { name: "Numbers", exact: true }).click();
  await expect(page.locator("[data-handle]").first()).toBeVisible();
  await panel.getByRole("button", { name: "Parts", exact: true }).click();
  await expect(several).toHaveAttribute("aria-pressed", "false");
  await part("Seat").click();
  await expect(path(page).last()).toHaveText("Seat");
  await expect(list).toBeHidden();
});

test("a phone shows the parts, the numbers and the colors one at a time", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await edit(page);
  const panel = page.locator("#edit");
  const fold = (name: string) => panel.getByRole("button", { name, exact: true });
  for (const name of ["Parts", "Numbers", "Color & material"]) {
    await expect(fold(name)).toBeInViewport({ ratio: 1 });
    await expect(fold(name)).toHaveAttribute("aria-expanded", "false");
  }
  await expect(panel.locator(".parts")).toBeHidden();
  await fold("Numbers").click();
  await expect(fold("Numbers")).toHaveAttribute("aria-expanded", "true");
  await expect(panel.getByRole("spinbutton").first()).toBeVisible();
  await expect(panel.locator(".three button").first()).toBeVisible();
  await expect(panel.getByRole("button", { name: "Put on the floor" })).toBeVisible();
  await fold("Color & material").click();
  await expect(panel.locator(".three button").first()).toBeHidden();
  await expect(panel.locator(".ignored")).toContainText("EXAMPLE_note");
  await expect(panel.getByRole("spinbutton").first()).toBeHidden();
  await fold("Parts").click();
  await panel.locator(".parts").getByRole("button", { name: "Back" }).click();
  await expect(path(page).last()).toHaveText("Back");
  await expect(fold("Parts")).toHaveAttribute("aria-expanded", "false");
  await expect(panel.locator(".parts")).toBeHidden();
  const remove = panel.getByRole("button", { name: "Delete part" });
  for (const name of ["Numbers", "Color & material"]) {
    await fold(name).click();
    await expect(remove).toBeInViewport({ ratio: 1 });
  }
  await expect(panel.locator(".material").first()).toBeVisible();
  await press(page, "Close editor");
  await press(page, "More");
  await press(page, "日本語");
  await press(page, "編集");
  await expect(fold("部品")).toBeVisible();
  await expect(fold("数値")).toBeVisible();
  await expect(fold("色と材質")).toBeVisible();
});

for (const [width, height] of [
  [1280, 720],
  [390, 844],
  [320, 640],
] as const) {
  test(`every sentence fits at ${width} px, in both languages`, async ({ page }) => {
    await page.setViewportSize({ width, height });
    await open(page, "bones.glb");
    const fits = async () => {
      // `text-overflow` may only cut names of parts, and here they are short.
      const wrong = await page.evaluate(() =>
        [
          ...document.querySelectorAll<HTMLElement>(
            ".tools button, #edit *, #error *, dialog, dialog *",
          ),
        ]
          .filter((e) => e.checkVisibility())
          .filter((e) => {
            const { left, right } = e.getBoundingClientRect();
            return e.scrollWidth > e.clientWidth + 1 || left < 0 || right > innerWidth;
          })
          .map((e) => e.textContent),
      );
      expect(wrong).toEqual([]);
      const tops = await page
        .locator(".tools:visible button:visible")
        .evaluateAll((all) => all.map((e) => e.getBoundingClientRect().top));
      expect([...new Set(tops)]).toHaveLength(1);
      const answers = await page
        .locator(".answers button")
        .evaluateAll((all) => all.map((e) => e.getBoundingClientRect()));
      // One row, or one under the other where there is no room: never two and one.
      const rows = new Set(answers.map((box) => box.top)).size;
      const columns = new Set(answers.map((box) => box.left)).size;
      expect(Math.min(rows, columns)).toBeLessThanOrEqual(1);
    };
    const speak = async (language: string) => {
      if (width < 700) await press(page, language === "日本語" ? "More" : "その他");
      await press(page, language);
    };
    for (const [language, editing, done] of [
      ["日本語", "Edit", "Close editor"],
      ["English", "編集", "編集を閉じる"],
    ] as const) {
      await fits();
      await press(page, editing);
      await expect(page.locator("body")).toHaveAttribute("data-editing", "");
      await fits();
      await page.mouse.click(...(await middle(page)));
      await expect(path(page).last()).toHaveText("box");
      await fits();
      await page.locator("#edit .three button").first().click();
      await drop(page, "chair.glb");
      await expect(page.getByRole("dialog")).toBeVisible();
      await fits();
      await page.keyboard.press("Escape");
      await gone(page);
      await page.keyboard.press("ControlOrMeta+z");
      await press(page, done);
      await speak(language);
    }
    for (const [language, editing, done] of [
      ["日本語", "Edit", "Close editor"],
      ["English", "編集", "編集を閉じる"],
    ] as const) {
      await page.locator("#files").setInputFiles(fixture("chair.glb"));
      await expect(page).toHaveTitle("chair.glb – lens3");
      await press(page, editing);
      await expect(page.locator("body")).toHaveAttribute("data-editing", "");
      await page.mouse.click(...(await middle(page)));
      await expect(page.locator(".segment button")).toHaveCount(2);
      await fits();
      // A phone leaves out the groups in between, until one is closer.
      const group = path(page).nth(1);
      if (!(await group.isVisible())) await path(page).nth(2).click();
      await group.click();
      await expect(page.locator(".material")).toHaveCount(3);
      await fits();
      await page.locator("#files").setInputFiles(fixture("quad.glb"));
      await expect(page).toHaveTitle("quad.glb – lens3");
      await press(page, editing);
      await expect(page.locator("body")).toHaveAttribute("data-editing", "");
      await page.mouse.click(...(await middle(page)));
      await page.keyboard.press("Delete");
      await expect(page.locator(".danger")).toBeHidden();
      await fits();
      await page.keyboard.press("ControlOrMeta+z");
      await press(page, done);
      await speak(language);
    }
    await page.locator("#files").setInputFiles(box());
    await expect(page).toHaveTitle("box.stl – lens3");
    for (const [language, editing, done] of [
      ["日本語", "Edit", "Close editor"],
      ["English", "編集", "編集を閉じる"],
    ] as const) {
      await press(page, editing);
      if (language === "日本語") await press(page, "Turn 90° Y");
      await page.locator('[data-do="saveGlb"]').click();
      await expect(page.getByRole("dialog")).toBeVisible();
      await fits();
      await page.keyboard.press("Escape");
      await gone(page);
      await press(page, done);
      await speak(language);
    }
  });
}

test.describe("what is saved looks the same", () => {
  test.use({ baseURL: `http://localhost:${process.env.LENS3_TEST_PORT ?? 5391}` });

  for (const name of [
    ...["chair.glb", "bones.glb", "tube.glb", "moves.glb", "meshopt.glb", "draco.glb", "ktx2.glb"],
    ...["data.gltf", "outside/outside.gltf", "tube.obj", "tube.stl", "tube.fbx", "tube.pcd"],
  ]) {
    test(name, async ({ page }) => {
      await page.waitForFunction(() => window.page);
      const result = await page.evaluate(async (name) => {
        const { viewer, startEditor, folder, look, different } = window.page;
        const { canvas } = viewer;
        const autoplay = false;
        await viewer.load(folder(name), { autoplay });
        const { camera } = viewer;
        const original = look(camera);
        const { min = [], max = [] } = viewer.info ?? {};
        const size = Math.max(...max.map((v, i) => v - (min[i] ?? 0)));
        const editor = await startEditor(viewer);
        const { parts } = editor;
        // The first and the last part and one in the middle, and then everything
        const some = [...new Set([0, parts.length >> 1, parts.length - 1])];
        const axis = [0.6, 0.8, 0] as const;
        for (const i of some) {
          editor.select(parts[i]?.node);
          const at = editor.middle;
          editor.move({ at, by: [size / 20, size / 30, 0], axis, angle: 0.6, scale: 1.2 });
        }
        editor.select();
        editor.move({ at: editor.middle, axis: [0, 1, 0], angle: 0.4, scale: 0.9 });
        const edited = look(camera);
        const file = new Uint8Array(await editor.toGlb().arrayBuffer());
        const info = await viewer.load(file, { autoplay });
        const again = look(camera);
        return {
          shots: edited.length,
          missing: info?.missing,
          all: edited.length * canvas.width * canvas.height,
          seen: different(edited, undefined, 2),
          changed: different(edited, original, 8),
          wrong: different(edited, again, 8),
        };
      }, name);
      expect(result.missing).toEqual([]);
      expect(result.shots).toBe({ "tube.glb": 3, "tube.fbx": 3, "moves.glb": 6 }[name] ?? 1);
      expect(result.seen).toBeGreaterThan(1000);
      expect(result.changed).toBeGreaterThan(1000);
      expect(result.wrong).toBeLessThanOrEqual(result.all / 1000);
    });
  }

  const COPIES = ["bones", "tube", "moves", "meshopt", "draco", "old-material"];
  for (const name of ["chair.glb", ...COPIES.map((n) => `${n}.glb`), "boxes.fbx"]) {
    test(`a part deleted or painted: ${name}`, async ({ page }) => {
      const data = () => {
        if (name === "boxes.fbx") return Buffer.from(boxes());
        const file = readFileSync(fixture(name));
        return name === "chair.glb" ? file : Buffer.from(twice(file, [3, 0, 0], true));
      };
      await page.waitForFunction(() => window.page);
      const result = await page.evaluate(
        async ([name = "", base64 = ""]) => {
          const { viewer, startEditor, look, different } = window.page;
          const bytes = Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
          const autoplay = false;
          const load = (data: Uint8Array<ArrayBuffer>) =>
            viewer.load({ name, read: async () => data }, { autoplay });
          await load(bytes);
          const { camera } = viewer;
          const original = look(camera);
          let editor = await startEditor(viewer);

          /** A part that shares its material with others */
          const part = editor.parts.find(({ node }) => {
            editor.select(node);
            return editor.materials.some((m) => m.users > m.selected);
          })?.node;
          const remove = () => {
            editor.select(part);
            editor.remove();
          };
          const save = async () => new Uint8Array(await editor.toGlb().arrayBuffer());
          remove();
          const without = look(camera);
          const files = [await save()];
          const edited = [without];
          // The view of all is closer now, and not any more when the part is back.
          viewer.fit();
          editor.undo();
          viewer.fit();
          const back = different(look(viewer.camera), original, 0);

          // What the others look like: the same as if nothing was painted, or not
          const others: number[] = [];
          for (const everywhere of [false, true]) {
            editor.select(part);
            for (const m of editor.materials) {
              const wanted = everywhere
                ? { color: 0xffd040, opacity: 0.6, image: false }
                : { color: 0x3060ff, metal: 0.9, roughness: 0.3 };
              const known = Object.entries(wanted).filter(([key]) => key in m.look);
              editor.paint(m.index, Object.fromEntries(known), everywhere);
            }
            editor.select();
            edited.push(look(camera));
            files.push(await save());
            remove();
            others.push(different(look(camera), without, 0));
            while (editor.canUndo) editor.undo();
          }
          const undone = different(look(camera), original, 0);

          const again: ArrayLike<number>[][] = [];
          const missing: string[] = [];
          for (const [i, file] of files.entries()) {
            const info = await viewer.load(file, { autoplay });
            missing.push(...(info?.missing ?? []));
            again.push(look(camera));
            if (i !== 1) continue;
            // Only this part was painted, so the file without it is the one that never was.
            editor = await startEditor(viewer);
            remove();
            others.push(different(look(camera), without, 8));
          }
          return {
            ...{ missing, back, undone, others },
            seen: edited.map((shots) => different(shots, undefined, 2)),
            changed: edited.map((shots) => different(shots, original, 8)),
            wrong: edited.map((shots, i) => different(shots, again[i], 8)),
          };
        },
        [name, data().toString("base64")],
      );
      expect(result.missing).toEqual([]);
      expect([result.back, result.undone]).toEqual([0, 0]);
      for (const n of result.seen) expect(n).toBeGreaterThan(1000);
      // Some parts are small, so what is wrong is measured by what was changed.
      result.changed.forEach((n, i) => {
        expect(n).toBeGreaterThan(300);
        expect(result.wrong[i]).toBeLessThanOrEqual(n / 50);
      });
      const [one, all, saved] = result.others;
      expect(one).toBe(0);
      expect(all).toBeGreaterThan(300);
      expect(saved).toBeLessThanOrEqual((result.changed[1] ?? 0) / 50);
    });
  }

  test("the box is exact, also of what was turned", async ({ page }) => {
    await page.waitForFunction(() => window.page);
    for (const name of ["chair.glb", "bones.glb", "tube.glb", "moves.glb"]) {
      const { box, info } = await page.evaluate(async (name) => {
        const { viewer, startEditor } = window.page;
        const autoplay = false;
        await viewer.load(name, { autoplay });
        const editor = await startEditor(viewer);
        editor.move({ at: editor.middle, axis: [0.6, 0, 0.8], angle: 0.7 });
        const { box } = editor;
        const file = new Uint8Array(await editor.toGlb().arrayBuffer());
        const info = await viewer.load(file, { autoplay });
        return { box: box.flat(), info: [...(info?.min ?? []), ...(info?.max ?? [])] };
      }, name);
      expect(info).toHaveLength(6);
      for (const [i, v] of info.entries()) expect(box[i], name).toBeCloseTo(v, 4);
    }
  });

  test("the example of the README works", async ({ page }) => {
    // Both have the same one, and the page has it from there.
    const code = (name: string) =>
      readFileSync(join(import.meta.dirname, "..", name), "utf8")
        .split("```")
        .filter((c) => c.includes('"lens3/edit"'));
    expect(code("README.md")).toHaveLength(1);
    expect(code("README.ja.md")).toEqual(code("README.md"));
    await page.route("**/model.glb", (route) => route.fulfill({ path: fixture("chair.glb") }));
    // What the page before still loads would fail.
    await page.waitForFunction(() => window.page);
    await page.goto("/example.html");
    await expect(page.locator("body")).toHaveAttribute("data-ready", "");
    const save = async () => {
      const link = page.locator("a[download]");
      const before = await link.getAttribute("href");
      await press(page, "Save");
      await expect(link).not.toHaveAttribute("href", before ?? "");
      const download = page.waitForEvent("download");
      await link.click();
      return read(await saved(await download)).json.nodes;
    };
    const before = await save();
    await page.locator("canvas").click();
    const after = await save();
    const turned = after.filter(
      (n: unknown, i: number) => JSON.stringify(n) !== JSON.stringify(before[i]),
    );
    expect(turned.map((n: { name: string }) => n.name)).toEqual(["Back"]);
    await press(page, "Undo");
    expect(await save()).toEqual(before);
  });

  test("an editor ends with dispose, with the next editor and with the next model", async ({
    page,
  }) => {
    await page.waitForFunction(() => window.page);
    const found = await page.evaluate(async () => {
      const { viewer, startEditor } = window.page;
      await viewer.load("chair.glb");
      const shot = () => viewer.toDataURL();
      const plain = shot();
      const first = await startEditor(viewer);
      let changes = 0;
      first.addEventListener("change", () => changes++);
      first.select(first.parts[0]?.node);
      first.remove();
      const edited = shot();
      const glb = first.toGlb();

      const second = await startEditor(viewer);
      const afterSecond = [first.closed, second.closed, shot() === plain, changes];
      first.select(first.parts[0]?.node);
      first.undo();
      first.preview({ by: [1, 0, 0], at: [0, 0, 0] });
      const ignored = [first.selected.length, first.canUndo, shot() === plain, changes];
      const kept = first.toGlb().size === glb.size;

      second.dispose();
      second.dispose();
      // Started before the model was gone, or not at all
      const third = startEditor(viewer).then(
        (editor) => editor,
        (e: { code?: string }) => e.code,
      );
      await viewer.load("quad.glb");
      const late = await third;
      const stale = typeof late === "object" ? late.closed && "no-model" : late;
      first.paint(0, { metal: 1 }, true);
      const quiet = changes;
      const over = second.closed;
      return { edited: edited !== plain, afterSecond, ignored, kept, stale, over, quiet };
    });
    expect(found).toEqual({
      edited: true,
      afterSecond: [true, false, true, 3],
      ignored: [0, true, true, 3],
      kept: true,
      stale: "no-model",
      over: true,
      quiet: 3,
    });
  });

  test("what becomes metal shows the sky, until it is none again", async ({ page }) => {
    const { json, bin } = read(readFileSync(fixture("balls.glb")));
    for (const m of json.materials) m.pbrMetallicRoughness.metallicFactor = 0;
    const dull = Buffer.from(write(json, bin)).toString("base64");
    await page.waitForFunction(() => window.page);
    const result = await page.evaluate(async (dull) => {
      const { viewer, startEditor, look, different } = window.page;
      await viewer.load("balls.glb");
      const { camera } = viewer;
      const metal = look(camera);
      await viewer.load(Uint8Array.from(atob(dull), (c) => c.charCodeAt(0)));
      const none = look(camera);
      const editor = await startEditor(viewer);
      const paint = (value: number) => {
        for (const index of [0, 1, 2]) editor.paint(index, { metal: value }, true);
      };
      const undo = () => {
        for (let i = 0; i < 3; i++) editor.undo();
      };
      const from = (shots: ArrayLike<number>[]) => different(look(camera), shots, 0);
      const out = [different(metal, none, 8)];
      paint(1);
      out.push(from(metal));
      paint(0);
      out.push(from(none));
      undo();
      out.push(from(metal));
      undo();
      out.push(from(none));
      return out;
    }, dull);
    expect(result[0]).toBeGreaterThan(1000);
    expect(result.slice(1)).toEqual([0, 0, 0, 0]);
  });
});
