// Draws the pictures of the samples (on nothing) and of the examples (on a color) with miru3d itself.
// Run it again after a model or the light changed:
//   mise exec -- node demo/scripts/previews.mjs [name ...]
import { writeFileSync } from "node:fs";
import { join, relative } from "node:path";
import { chromium } from "@playwright/test";

const demo = join(import.meta.dirname, "..");
const repo = join(demo, "..");

/** The light of src/look.ts that a picture has, unless it says more */
const studio = { light: "studio", shadows: true, tone: true, exposure: 1 };
const DINOS = { model: "demo/src/dinos.glb", time: 1.2, camera: { yaw: -0.08, pitch: 0.2 } };
const ORRERY = { model: "demo/src/orrery.glb", time: 2, camera: { yaw: 0.5, pitch: 0.32 } };
const CHAIR = { model: "fixtures/chair.glb", camera: { yaw: 0.6, pitch: 0.3 } };

// `zoom` is the share of the distance at which all of it is in view.
const sample = { width: 352, height: 208, folder: "src" };
const PICTURES = {
  dinos: { ...sample, ...DINOS, zoom: 0.62 },
  orrery: { ...sample, ...ORRERY, zoom: 0.66 },
  house: { ...sample, model: "fixtures/house.vox", camera: { yaw: 0.5, pitch: 0.3 }, zoom: 0.62 },
  knot: { ...sample, model: "demo/src/knot.spz", camera: { yaw: 0.5, pitch: 0.3 }, zoom: 0.55 },

  hello: { ...DINOS, zoom: 0.68, color: "#dfe9ea" },
  "light-and-shadows": {
    ...DINOS,
    look: { ...studio, light: "evening" },
    zoom: 0.72,
    color: "#f3dfcb",
  },
  environment: { ...ORRERY, zoom: 0.62, color: "#e9e1cf" },
  camera: { ...ORRERY, target: [0, 0.212, 0], zoom: 0.2, color: "#f2e6d6" },
  animation: {
    model: "fixtures/moves.glb",
    time: 0.6,
    camera: { yaw: 0.25, pitch: 0.15 },
    zoom: 0.8,
    color: "#dcebf3",
  },
  limits: { ...CHAIR, zoom: 0.64, color: "#dbe6ea" },
  "open-files": {
    model: "fixtures/house.vox",
    camera: { yaw: 0.5, pitch: 0.3 },
    zoom: 0.66,
    color: "#e3ead7",
  },
  formats: {
    model: "fixtures/tube.glb",
    camera: { yaw: 0.5, pitch: 0.3 },
    zoom: 0.84,
    color: "#ece9da",
  },
  splats: {
    model: "demo/src/knot.spz",
    camera: { yaw: 0.5, pitch: 0.35 },
    zoom: 0.62,
    color: "#e4e1ea",
  },
  edit: {
    ...CHAIR,
    camera: { yaw: -0.7, pitch: 0.35 },
    zoom: 0.6,
    paint: { Seat: 0xd9503f, Back: 0xecb950 },
    color: "#dce6ee",
  },
};

/** Runs in the page */
async function draw({ base, model, name, width, height, look, ...picture }) {
  const { camera, target, zoom, time = 0, color, paint } = picture;
  const from = (path) => import(`${base}/${path}`);
  const { createViewer } = await from("demo/node_modules/miru3d/dist/js/index.js");
  const importers = await from("demo/node_modules/miru3d/dist/js/importers/all.js");
  const { optionsOf } = await from("demo/src/look.ts");
  const canvas = document.createElement("canvas");
  canvas.style.cssText = `display: block; width: ${width}px; height: ${height}px`;
  document.body.replaceChildren(canvas);
  const viewer = await createViewer(canvas, {
    ...optionsOf(look),
    importers: importers.default,
  });
  await viewer.load(`${base}/${model}`, {
    name,
    camera,
    autoplay: false,
    time,
    waitForImages: true,
  });
  if (target) {
    // Looks at this point, from the side and the distance that it has now
    const { eye, target: middle, ...rest } = viewer.camera;
    viewer.setCamera({ ...rest, eye: eye.map((x, i) => x - middle[i] + target[i]), target });
  }
  viewer.zoom(zoom);
  if (paint) {
    const { startEditor } = await from("demo/node_modules/miru3d/dist/js/edit/index.js");
    const editor = await startEditor(viewer);
    for (const [part, color] of Object.entries(paint)) {
      editor.select(editor.parts.find(({ name }) => name === part).node);
      for (const { index } of editor.materials) editor.paint(index, { color, image: false });
    }
    editor.select(undefined);
  }
  await new Promise((done) => setTimeout(done, 400));
  let blob = await viewer.toBlob("image/webp");
  if (color) {
    const flat = new OffscreenCanvas(width, height);
    const context = flat.getContext("2d");
    const light = context.createRadialGradient(
      ...[width / 2, height * 0.55, 0],
      ...[width / 2, height * 0.55, width * 0.6],
    );
    light.addColorStop(0, `color-mix(in srgb, ${color}, white 55%)`);
    light.addColorStop(1, color);
    context.fillStyle = light;
    context.fillRect(0, 0, width, height);
    context.drawImage(await createImageBitmap(await viewer.toBlob()), 0, 0, width, height);
    blob = await flat.convertToBlob({ type: "image/webp", quality: 0.85 });
  }
  viewer.dispose();
  return [...new Uint8Array(await blob.arrayBuffer())];
}

const wanted = process.argv.slice(2);
const names = wanted.length ? wanted : Object.keys(PICTURES);
const { createServer } = await import(join(demo, "node_modules/vite/dist/node/index.js"));
const server = await createServer({
  configFile: false,
  root: repo,
  logLevel: "error",
  server: { port: 0, hmr: false },
  optimizeDeps: { noDiscovery: true, include: [] },
  plugins: [
    {
      name: "blank",
      configureServer({ middlewares }) {
        middlewares.use("/blank", (_, response) => {
          response.setHeader("content-type", "text/html");
          response.end("<!doctype html><title>Previews</title>");
        });
      },
    },
  ],
});
const browser = await chromium.launch();
try {
  await server.listen();
  const base = `http://localhost:${server.httpServer.address().port}`;
  const page = await browser.newPage({ deviceScaleFactor: 1 });
  page.on("pageerror", (error) => console.error(error.message));
  await page.goto(`${base}/blank`);
  for (const name of names) {
    const picture = {
      look: studio,
      width: 960,
      height: 660,
      folder: `examples/${name}`,
      ...PICTURES[name],
    };
    const bytes = await page.evaluate(draw, {
      ...picture,
      base,
      name: picture.model.split("/").at(-1),
    });
    const file = join(
      demo,
      picture.folder,
      picture.folder === "src" ? `${name}.webp` : "preview.webp",
    );
    writeFileSync(file, Uint8Array.from(bytes));
    console.log(`${relative(repo, file)} ${(bytes.length / 1024).toFixed(1)} KB`);
  }
} finally {
  await browser.close();
  await server.close();
}
