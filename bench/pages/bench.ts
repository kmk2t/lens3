// What both pages do in the same way: how the time is taken, and where the camera is.

/** One of the two: miru3d or three.js */
export interface Side {
  gl: WebGL2RenderingContext;
  /** Until the model is in the scene with all its images */
  load(file: Uint8Array<ArrayBuffer>, name: string): Promise<void>;
  /** The lowest and the highest corner */
  box(): [readonly number[], readonly number[]];
  look(eye: number[], target: number[], near: number, far: number): void;
  /** 0 when the model does not move */
  duration(): number;
  seek(time: number): void;
  draw(): void;
}

export const FOV = 45;

function start(side: Side) {
  const pixel = new Uint8Array(4);
  /** Reading a pixel waits for everything that was drawn. */
  const finish = () => side.gl.readPixels(0, 0, 1, 1, side.gl.RGBA, side.gl.UNSIGNED_BYTE, pixel);

  let longest = 0;
  new PerformanceObserver((list) => {
    for (const task of list.getEntries()) longest = Math.max(longest, task.duration);
  }).observe({ type: "longtask" });

  function around(turn: number) {
    const [min, max] = side.box();
    const sizes = min.map((v, i) => (max[i] ?? 0) - v);
    const target = min.map((v, i) => v + (sizes[i] ?? 0) / 2);
    const away = Math.hypot(...sizes) / 2 / Math.sin((FOV / 2) * (Math.PI / 180));
    const way = [Math.sin(turn) * 0.9, 0.44, Math.cos(turn) * 0.9];
    const eye = target.map((v, i) => v + (way[i] ?? 0) * away);
    side.look(eye, target, away / 100, away * 3);
  }

  async function open(url: string) {
    const file = new Uint8Array(await (await fetch(url)).arrayBuffer());
    longest = 0;
    const from = performance.now();
    await side.load(file, url.split("/").at(-1) ?? "");
    side.draw();
    finish();
    const at = performance.now();
    // The browser tells about a long task only after it.
    await new Promise((done) => setTimeout(done, 100));
    return { at, time: at - from, blocked: longest };
  }

  /** One frame after the other, without a wait for the screen, in milliseconds */
  function frames(count: number, moving: boolean) {
    const [page, whole]: [number[], number[]] = [[], []];
    const length = side.duration();
    // The first ones are for the browser to get ready.
    for (let i = -10; i < count; i++) {
      const from = performance.now();
      if (moving) side.seek((((i + 10) / 60) % 1) * length);
      else around(i * 0.05);
      side.draw();
      const drawn = performance.now();
      finish();
      if (i < 0) continue;
      page.push(drawn - from);
      whole.push(performance.now() - from);
    }
    return { page, whole };
  }

  /** How often one frame calls WebGL, and how many of the calls draw something */
  function calls(moving: boolean) {
    const gl = side.gl as unknown as Record<string, unknown>;
    let [all, draws] = [0, 0];
    const members = Object.entries(
      Object.getOwnPropertyDescriptors(WebGL2RenderingContext.prototype),
    );
    const names = members.flatMap(([name, { value }]) =>
      typeof value === "function" && name !== "constructor" ? [name] : [],
    );
    for (const name of names) {
      const own = gl[name] as (...args: unknown[]) => unknown;
      const draw = /^draw(Arrays|Elements|Range)/.test(name);
      gl[name] = (...args: unknown[]) => {
        all++;
        if (draw) draws++;
        return own.apply(side.gl, args);
      };
    }
    if (moving) side.seek(side.duration() / 3);
    else around(1);
    side.draw();
    for (const name of names) delete gl[name];
    return { all, draws };
  }

  /** Of the page and its workers with their WASM, in bytes, without what the GPU has */
  async function memory() {
    const { measureUserAgentSpecificMemory: measure } = performance as unknown as {
      measureUserAgentSpecificMemory(): Promise<{ bytes: number }>;
    };
    return (await measure.call(performance)).bytes;
  }

  return { open, frames, calls, memory, moves: () => side.duration() > 0 };
}

declare global {
  interface Window {
    bench: ReturnType<typeof start>;
    /** From the moment the page was asked for until the model of `?first=` was on the screen */
    first: number;
  }
}

/** With `?first=<url>`, the page opens a model as soon as it can, like a page that shows a product. */
export async function run(side: Side) {
  const bench = start(side);
  const url = new URLSearchParams(location.search).get("first");
  if (url) window.first = (await bench.open(url)).at;
  window.bench = bench;
}
