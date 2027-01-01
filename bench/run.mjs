// Measures what someone waits for, next to three.js. bench/README.md tells how:  node bench/run.mjs
//   --only <name,…>   only these models, or "first" for the first page
//   --runs <n>        how often each model is opened. Default: 3
//   --no-three        only miru3d
//   --save            writes the numbers to bench/results.json and bench/README.md
import { createHash } from "node:crypto";
import { once } from "node:events";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { availableParallelism, cpus, loadavg } from "node:os";
import { basename, extname, join } from "node:path";
import { parseArgs } from "node:util";
import { Worker } from "node:worker_threads";
import { gzipSync } from "node:zlib";
import { chromium } from "@playwright/test";
import { build } from "vite";
import { MODELS } from "./models.mjs";
import { compare, median, report } from "./report.mjs";

const root = join(import.meta.dirname, "..");
const [pages, models] = [join(root, "dist/bench"), join(root, ".artifacts/bench")];
const results = join(import.meta.dirname, "results.json");
const { values: options } = parseArgs({
  options: {
    only: { type: "string" },
    runs: { type: "string", default: "3" },
    "no-three": { type: "boolean", default: false },
    save: { type: "boolean", default: false },
  },
});
const runs = Number(options.runs);
if (!Number.isInteger(runs) || runs < 1) throw new Error("--runs needs a number from 1");
const only = options.only?.split(",");
const unknown = only?.filter((name) => name !== "first" && !(name in MODELS)) ?? [];
if (unknown.length) throw new Error(`no such model: ${unknown}. ${Object.keys(MODELS).join(", ")}`);
if (options.save && (only || options["no-three"])) throw new Error("--save needs all the models");

/** The files of every model that is measured. They are made again only when this code changes. */
async function makeModels() {
  const code = ["bench/models.mjs", "scripts/gltf.mjs", "scripts/splats.mjs"];
  const hash = createHash("sha256");
  for (const file of code) hash.update(readFileSync(join(root, file)));
  const folder = hash.digest("hex").slice(0, 12);
  mkdirSync(join(models, folder), { recursive: true });
  const [list, missing] = [[], []];
  for (const [name, model] of Object.entries(MODELS)) {
    const wanted = !only || only.includes(name);
    // The first page shows the small one.
    if (!wanted && name !== "small") continue;
    for (const times of model.more ? [1, 4] : [1]) {
      const id = times === 1 ? name : `${name}-4x`;
      const file = `${folder}/${id}.${model.file}`;
      const path = join(models, file);
      if (!existsSync(path)) missing.push({ name, times, path });
      if (wanted) list.push({ id, file, cold: model.cold, compared: model.three !== false });
    }
  }
  const make = async () => {
    for (let next = missing.shift(); next; next = missing.shift()) {
      console.log(`making ${basename(next.path)}`);
      const worker = new Worker(new URL("./make.mjs", import.meta.url), { workerData: next });
      const [code] = await once(worker, "exit");
      if (code) throw new Error(`no ${next.path}`);
    }
  };
  await Promise.all(Array.from({ length: Math.ceil(availableParallelism() / 2) }, make));
  return { list, small: `${folder}/small.glb` };
}

const TYPES = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
function serve() {
  const server = createServer(async (req, res) => {
    const path = new URL(req.url, "http://localhost").pathname;
    const model = path.startsWith("/models/");
    const file = model ? join(models, path.slice(8)) : join(pages, path);
    const data = await readFile(file).catch(() => undefined);
    if (!data) return res.writeHead(404).end();
    res.writeHead(200, {
      "content-type": TYPES[extname(path)] ?? "application/octet-stream",
      // The browser tells how much memory a page has only when no other site can be in it.
      "cross-origin-opener-policy": "same-origin",
      "cross-origin-embedder-policy": "require-corp",
    });
    res.end(data);
  });
  return new Promise((done) => server.listen(0, "localhost", () => done(server)));
}

/**
 * The system keeps every shader that it has built, also for the next browser. This makes them new, as
 * they are for someone who comes for the first time: with a line that does nothing.
 */
function renewShaders() {
  const { shaderSource } = WebGL2RenderingContext.prototype;
  const number = 1 + Math.floor(Math.random() * 1e6);
  WebGL2RenderingContext.prototype.shaderSource = function (shader, source) {
    const fragment = this.getShaderParameter(shader, this.SHADER_TYPE) === this.FRAGMENT_SHADER;
    const never = fragment ? `if (gl_FragCoord.x == -${number}.5) discard;` : "";
    const line = never || `if (gl_VertexID == -${number}) return;`;
    shaderSource.call(this, shader, source.replace(/void main\(\)\s*\{/, `$&${line}`));
  };
}

/** A new page each time, so the WASM has no memory yet. With `cold`, the shaders are new too. */
async function withPage(browser, url, cold, use) {
  const context = await browser.newContext({ viewport: { width: 1280, height: 720 } });
  if (cold) await context.addInitScript(renewShaders);
  const page = await context.newPage();
  const failed = [];
  page.on("pageerror", (error) => failed.push(error.message));
  try {
    await page.goto(url);
    await page.waitForFunction(() => window.bench, undefined, { timeout: 60_000 });
    return await use(page);
  } catch (error) {
    throw new Error(`${url}: ${[error.message, ...failed].join("\n")}`);
  } finally {
    await context.close();
  }
}

const samples = {};
const add = (id, side, numbers) => {
  samples[id] ??= {};
  samples[id][side] ??= {};
  for (const [what, value] of Object.entries(numbers)) {
    samples[id][side][what] ??= [];
    samples[id][side][what].push(value);
  }
};

async function measure(browser, origin, side, { id, file, cold }) {
  const numbers = await withPage(browser, `${origin}/${side}.html`, cold, (page) =>
    page.evaluate(async (url) => {
      const { bench } = window;
      const { time, blocked } = await bench.open(url);
      const moving = bench.moves();
      const { page, whole } = bench.frames(30, moving);
      const { all, draws } = bench.calls(moving);
      return { open: time, blocked, page, whole, calls: all, draws, memory: await bench.memory() };
    }, `/models/${file}`),
  );
  add(id, side, { ...numbers, page: median(numbers.page), whole: median(numbers.whole) });
}

/** What a visitor waits for and downloads, with nothing in the cache */
async function first(origin, side, small) {
  const browser = await launch();
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  await page.addInitScript(renewShaders);
  const bodies = [];
  page.on("response", (res) => {
    if (!res.url().includes("/models/")) bodies.push(res.body());
  });
  await page.goto(`${origin}/${side}.html?first=/models/${small}`);
  await page.waitForFunction(() => window.first, undefined, { timeout: 10_000 });
  const time = await page.evaluate(() => window.first);
  const size = (await Promise.all(bodies)).reduce((sum, b) => sum + gzipSync(b).length, 0);
  await browser.close();
  add("first", side, { open: time, size });
}

const { list, small } = await makeModels();
await build({ configFile: join(import.meta.dirname, "vite.config.ts"), logLevel: "warn" });
const server = await serve();
const launch = () =>
  chromium.launch({
    channel: "chromium",
    args: ["--enable-blink-features=ForceEagerMeasureMemory"],
  });
const browser = await launch();
const load = loadavg()[0];
let gpu;
try {
  const origin = `http://localhost:${server.address().port}`;
  gpu = await withPage(browser, `${origin}/miru3d.html`, false, (page) =>
    page.evaluate(() => {
      const gl = document.querySelector("canvas").getContext("webgl2");
      const more = gl.getExtension("WEBGL_debug_renderer_info");
      return gl.getParameter(more?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER);
    }),
  );
  const sides = options["no-three"] ? ["miru3d"] : ["miru3d", "three"];
  // Round after round, so that something else on the computer does not hit one model only.
  for (let run = 1; run <= runs; run++) {
    console.log(`run ${run} of ${runs}`);
    for (const side of sides) if (!only || only.includes("first")) await first(origin, side, small);
    for (const model of list) {
      for (const side of sides) {
        if (side === "miru3d" || model.compared) await measure(browser, origin, side, model);
      }
    }
  }
} finally {
  await browser.close();
  server.close();
}

const numbers = {
  ...{ cpu: cpus()[0].model, gpu, browser: browser.version(), runs },
  load: [load, loadavg()[0]].map((v) => Number(v.toFixed(1))),
  models: Object.fromEntries(
    Object.entries(samples).map(([id, sides]) => [
      id,
      Object.fromEntries(
        Object.entries(sides).map(([side, all]) => [
          side,
          Object.fromEntries(
            Object.entries(all).map(([what, values]) => [
              what,
              [median(values), Math.min(...values), Math.max(...values)].map((v) =>
                Number(v.toFixed(2)),
              ),
            ]),
          ),
        ]),
      ),
    ]),
  ),
};
console.log(report(numbers, MODELS));
if (existsSync(results)) console.log(compare(JSON.parse(readFileSync(results, "utf8")), numbers));
writeFileSync(join(models, "last.json"), `${JSON.stringify(numbers, null, 1)}\n`);
if (options.save) {
  writeFileSync(results, `${JSON.stringify(numbers)}\n`);
  const readme = join(import.meta.dirname, "README.md");
  const [before, after] = readFileSync(readme, "utf8").split(
    /<!-- results -->[\s\S]*<!-- \/results -->/,
  );
  const made = `<!-- results -->\n\n${report(numbers, MODELS)}\n\n<!-- /results -->`;
  writeFileSync(readme, `${before}${made}${after}`);
}
