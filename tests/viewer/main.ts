// The smallest page with the viewer in it. The tests use it through `window`.
import { type CameraState, createViewer, type ModelFiles, Viewer, ViewerError } from "miru3d";
import { startEditor } from "miru3d/edit";
import all from "miru3d/importers/all";

const canvas = document.querySelector("canvas") as HTMLCanvasElement;
const viewer = await createViewer(canvas, { background: 0x808080, importers: all });
// The viewer gets its size from an observer as well, which is called before this one.
await new Promise((done) => new ResizeObserver(done).observe(canvas));

/** The colors at points of the canvas, from 0 to 1, as "r,g,b" */
function colors(points: [number, number][]): string[] {
  const copy = document.createElement("canvas");
  [copy.width, copy.height] = [canvas.width, canvas.height];
  const context = copy.getContext("2d") as CanvasRenderingContext2D;
  viewer.render();
  context.drawImage(canvas, 0, 0);
  return points.map(([x, y]) =>
    [...context.getImageData(x * copy.width, y * copy.height, 1, 1).data.slice(0, 3)].join(),
  );
}

/** The files of a folder in fixtures/, without the ones in `hidden` */
function folder(name: string, hidden: string[] = []): ModelFiles {
  return {
    name,
    async read(file) {
      if (file !== undefined && hidden.includes(file)) return undefined;
      const url = new URL(file ?? name.split("/").at(-1) ?? "", new URL(name, location.href));
      const res = await fetch(url);
      return new Uint8Array(await res.arrayBuffer());
    },
  };
}

// biome-ignore lint/suspicious/noExplicitAny: the JSON of a file, with whatever is in it
type Json = any;
/** The bytes of a GLB in fixtures/, with its JSON changed */
async function changed(
  name: string,
  change: (json: Json) => void,
): Promise<Uint8Array<ArrayBuffer>> {
  const file = new Uint8Array(await (await fetch(name)).arrayBuffer());
  const end = 20 + new DataView(file.buffer).getUint32(12, true);
  const json = JSON.parse(new TextDecoder().decode(file.subarray(20, end)));
  change(json);
  const text = new TextEncoder().encode(JSON.stringify(json));
  const padded = text.length + (-text.length & 3);
  const glb = new Uint8Array(20 + padded + file.length - end).fill(32, 20, 20 + padded);
  glb.set(file.subarray(0, 20));
  glb.set(text, 20);
  glb.set(file.subarray(end), 20 + padded);
  new DataView(glb.buffer).setUint32(8, glb.length, true);
  new DataView(glb.buffer).setUint32(12, padded, true);
  return glb;
}

const code = (load: Promise<unknown>) =>
  load.then(
    () => "opened",
    (e: unknown) => (e instanceof ViewerError ? [e.code, ...e.files].join(" ") : String(e)),
  );

/** The model at three moments of every animation, seen by the same camera */
function look(camera: CameraState): ArrayLike<number>[] {
  const copy = new OffscreenCanvas(canvas.width, canvas.height);
  const context = copy.getContext("2d", { willReadFrequently: true });
  const moments = viewer.animations.flatMap((a, i) =>
    [0.13, 0.5, 0.86].map((t) => [i, a.duration * t] as const),
  );
  return (moments.length ? moments : [undefined]).map((at) => {
    if (at) {
      viewer.play(at[0]);
      viewer.pause();
      viewer.seek(at[1]);
    }
    viewer.setCamera(camera);
    viewer.render();
    context?.clearRect(0, 0, copy.width, copy.height);
    context?.drawImage(canvas, 0, 0);
    return context?.getImageData(0, 0, copy.width, copy.height).data ?? [];
  });
}

/** How many pixels are further apart than `by`, in all shots. Without `b`: from the background */
function different(a: ArrayLike<number>[], b: ArrayLike<number>[] | undefined, by: number) {
  return a.reduce((sum, shot, i) => {
    const other = b?.[i];
    let count = 0;
    for (let k = 0; k < shot.length; k += 4) {
      const far = (c: number) => Math.abs((shot[k + c] ?? 0) - (b ? (other?.[k + c] ?? 0) : 128));
      if (Math.max(far(0), far(1), far(2)) > by) count++;
    }
    return sum + count;
  }, 0);
}

function sides(): Uint8Array<ArrayBuffer> {
  const [width, height] = [64, 32];
  const head = new TextEncoder().encode(
    `#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y ${height} +X ${width}\n`,
  );
  const colors = [
    [
      [1, 0, 0],
      [0, 0, 1],
    ],
    [
      [1, 1, 0],
      [0, 1, 0],
    ],
    [
      [0, 0, 0],
      [1, 1, 1],
    ],
  ];
  const file = new Uint8Array(head.length + width * height * 4);
  file.set(head);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const around = ((x + 0.5) / width - 0.5) * 2 * Math.PI;
      const down = ((y + 0.5) / height) * Math.PI;
      const way = [
        Math.sin(down) * Math.cos(around),
        Math.cos(down),
        Math.sin(down) * Math.sin(around),
      ];
      const far = way.map(Math.abs);
      const axis = far.indexOf(Math.max(...far));
      const color = colors[axis]?.[(way[axis] ?? 0) > 0 ? 1 : 0] ?? [];
      file.set([...color.map((c) => c * 128), 130], head.length + (y * width + x) * 4);
    }
  }
  return file;
}

const page = {
  ...{ viewer, Viewer, createViewer, startEditor },
  ...{ colors, folder, changed, code, look, different, sides },
};
declare global {
  interface Window {
    page: typeof page;
    /** For a test that counts the images */
    decoded?: number;
  }
}
window.page = page;
